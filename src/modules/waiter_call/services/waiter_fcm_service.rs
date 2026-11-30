use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    core::AppState,
    modules::notifications::repositories::device_token_repo::list_active_tokens,
    modules::waiter_call::models::{TableWaiterCallRow, WaiterCallReason, WaiterCallSettingsRow},
};

pub async fn dispatch_ring_push(
    state: AppState,
    owner_user_id: Uuid,
    call: TableWaiterCallRow,
    settings: WaiterCallSettingsRow,
    is_escalated: bool,
) {
    if !state.fcm_oauth.is_configured() {
        return;
    }
    let Ok(bearer) = state.fcm_oauth.get_valid_bearer_token(&state.caches).await else {
        return;
    };
    let Ok(tokens) = list_active_tokens(&state.pool, owner_user_id).await else {
        return;
    };
    let reason = WaiterCallReason::from_lossy(&call.reason_kind);
    let title = if is_escalated {
        format!("PRIORITAS! {} Memanggil Lagi", call.seat_label_snapshot)
    } else {
        format!("PANGGILAN {}!", call.seat_label_snapshot)
    };
    let body = match call.guest_note.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(note) => format!("{} • \"{}\"", reason.label_id(), note),
        None => format!("{} ({})", reason.label_id(), call.zone_area_snapshot),
    };
    let http = reqwest::Client::new();
    let url = format!(
        "https://fcm.googleapis.com/v1/projects/{}/messages:send",
        state.fcm_oauth.resolved_project_id()
    );

    for tok in tokens {
        if settings.mute_when_aod_kiosk_active && tok.is_kiosk_aod_active {
            continue;
        }
        let payload = build_ring_payload(&tok.fcm_token, &call, &settings, &title, &body, reason, is_escalated);
        let _ = http.post(&url).bearer_auth(&bearer).json(&payload).send().await;
    }
}

pub async fn dispatch_stop_ring_push(
    state: AppState,
    owner_user_id: Uuid,
    call_id: Uuid,
    claimed_by_name: String,
) {
    if !state.fcm_oauth.is_configured() {
        return;
    }
    let Ok(bearer) = state.fcm_oauth.get_valid_bearer_token(&state.caches).await else {
        return;
    };
    let Ok(tokens) = list_active_tokens(&state.pool, owner_user_id).await else {
        return;
    };
    let http = reqwest::Client::new();
    let url = format!(
        "https://fcm.googleapis.com/v1/projects/{}/messages:send",
        state.fcm_oauth.resolved_project_id()
    );
    for tok in tokens {
        let payload = json!({
            "message": {
                "token": tok.fcm_token,
                "data": {
                    "type": "STOP_WAITER_RING",
                    "call_id": call_id.to_string(),
                    "claimed_by_name": claimed_by_name,
                },
                "android": { "priority": "HIGH", "ttl": "30s" },
                "apns": {
                    "headers": { "apns-priority": "5", "apns-push-type": "background" },
                    "payload": { "aps": { "content-available": 1 } }
                }
            }
        });
        let _ = http.post(&url).bearer_auth(&bearer).json(&payload).send().await;
    }
}

fn build_ring_payload(
    fcm_token: &str,
    call: &TableWaiterCallRow,
    settings: &WaiterCallSettingsRow,
    title: &str,
    body: &str,
    reason: WaiterCallReason,
    is_escalated: bool,
) -> Value {
    json!({
        "message": {
            "token": fcm_token,
            "data": {
                "type": "WAITER_CALL_RING",
                "call_id": call.id.to_string(),
                "store_id": call.store_id.to_string(),
                "seat_label": call.seat_label_snapshot,
                "zone_area": call.zone_area_snapshot,
                "reason_kind": reason.as_str(),
                "reason_label": reason.label_id(),
                "guest_note": call.guest_note.as_deref().unwrap_or(""),
                "is_escalated": if is_escalated { "true" } else { "false" },
                "quick_reply_default": settings.default_quick_reply_message,
                "quick_reply_secondary": settings.secondary_quick_reply_message,
                "title": title,
                "body": body,
            },
            "android": {
                "priority": "HIGH",
                "direct_boot_ok": true,
                "ttl": "120s",
                "notification": {
                    "channel_id": "waiter_call_urgent_bell",
                    "click_action": "FLUTTER_NOTIFICATION_CLICK",
                    "title": title,
                    "body": body,
                    "sound": "waiter_bell_chime",
                    "notification_priority": "PRIORITY_MAX",
                    "visibility": "PUBLIC",
                    "tag": format!("waiter_{}", call.id)
                }
            },
            "apns": {
                "headers": { "apns-priority": "10", "apns-push-type": "alert" },
                "payload": {
                    "aps": {
                        "alert": { "title": title, "body": body },
                        "sound": "default",
                        "category": "WAITER_CALL_BELL",
                        "interruption-level": "time-sensitive"
                    }
                }
            }
        }
    })
}
