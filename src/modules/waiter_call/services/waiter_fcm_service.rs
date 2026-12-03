use std::{sync::LazyLock, time::Duration};

use serde_json::{json, Value};
use tracing::{debug, error, info, warn};
use uuid::Uuid;

use crate::{
    core::AppState,
    modules::notifications::repositories::device_token_repo::{
        deactivate_stale_token, list_active_tokens, record_delivery_failure,
    },
    modules::waiter_call::models::{TableWaiterCallRow, WaiterCallReason, WaiterCallSettingsRow},
};

static WAITER_FCM_HTTP: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .pool_max_idle_per_host(16)
        .tcp_keepalive(Some(Duration::from_secs(60)))
        .timeout(Duration::from_secs(12))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
});

pub async fn dispatch_ring_push(
    state: AppState,
    owner_user_id: Uuid,
    call: TableWaiterCallRow,
    settings: WaiterCallSettingsRow,
    is_escalated: bool,
) {
    if !state.fcm_oauth.is_configured() {
        warn!(
            call_id = %call.id,
            store_id = %call.store_id,
            "🔔 WaiterCall FCM dilewati: FIREBASE_SERVICE_ACCOUNT_JSON / GOOGLE_APPLICATION_CREDENTIALS belum aktif."
        );
        return;
    }
    let bearer = match state.fcm_oauth.get_valid_bearer_token(&state.caches).await {
        Ok(b) => b,
        Err(err) => {
            error!(call_id = %call.id, error = %err, "Gagal mengambil OAuth2 Bearer token FCM untuk WaiterCall.");
            return;
        }
    };
    let tokens = match list_active_tokens(&state.pool, owner_user_id).await {
        Ok(t) => t,
        Err(err) => {
            error!(owner_user_id = %owner_user_id, error = %err, "Gagal membaca token perangkat WaiterCall.");
            return;
        }
    };
    if tokens.is_empty() {
        warn!(
            owner_user_id = %owner_user_id,
            call_id = %call.id,
            "🔔 WaiterCall FCM dilewati: belum ada FCM device token aktif terdaftar untuk akun bisnis ini."
        );
        return;
    }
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
    let project_id = state.fcm_oauth.resolved_project_id().to_string();
    let url = format!("https://fcm.googleapis.com/v1/projects/{project_id}/messages:send");

    for tok in tokens {
        if settings.mute_when_aod_kiosk_active && tok.is_kiosk_aod_active {
            debug!(token_id = %tok.id, "WaiterCall FCM diskip karena perangkat dalam mode AOD Kiosk.");
            continue;
        }
        let payload = build_ring_payload(&tok.fcm_token, &call, &settings, &title, &body, reason, is_escalated);
        send_fcm_payload(&state, &url, &bearer, &tok.fcm_token, &payload, "WAITER_CALL_RING").await;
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
    let project_id = state.fcm_oauth.resolved_project_id().to_string();
    let url = format!("https://fcm.googleapis.com/v1/projects/{project_id}/messages:send");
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
        send_fcm_payload(&state, &url, &bearer, &tok.fcm_token, &payload, "STOP_WAITER_RING").await;
    }
}

async fn send_fcm_payload(
    state: &AppState,
    url: &str,
    bearer: &str,
    fcm_token: &str,
    payload: &Value,
    kind: &str,
) {
    match WAITER_FCM_HTTP.post(url).bearer_auth(bearer).json(payload).send().await {
        Ok(resp) if resp.status().is_success() => {
            info!(kind, "🔔 WaiterCall FCM terkirim.");
        }
        Ok(resp) => {
            let code = resp.status().as_u16();
            let err_body = resp.text().await.unwrap_or_default();
            if code == 401 {
                state.fcm_oauth.invalidate_cache(&state.caches).await;
            }
            if code == 404 || err_body.contains("UNREGISTERED") || err_body.contains("Requested entity was not found") {
                warn!(kind, status = code, "Token FCM tidak valid / UNREGISTERED — dinonaktifkan otomatis.");
                let _ = deactivate_stale_token(&state.pool, fcm_token).await;
            } else {
                error!(kind, status = code, body = %err_body.chars().take(280).collect::<String>(), "FCM WaiterCall ditolak server Google.");
                let _ = record_delivery_failure(&state.pool, fcm_token).await;
            }
        }
        Err(err) => {
            error!(kind, error = %err, "Koneksi HTTP ke FCM gagal saat kirim WaiterCall.");
        }
    }
}

pub fn build_ring_payload(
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
                "channel_id": "waiter_call_urgent_bell_v2",
                "deep_link_path": "/waiter-call",
                "title": title,
                "body": body,
            },
            // Android intentionally sends high-priority DATA-ONLY without `android.notification`
            // so `firebaseMessagingBackgroundHandler` runs `WaiterCallPushHandler` when closed/killed,
            // playing looping alarm audio (`FLAG_INSISTENT` + `waiter_bell_chime`) and 1-tap ack actions.
            "android": {
                "priority": "HIGH",
                "direct_boot_ok": true,
                "ttl": "120s"
            },
            "apns": {
                "headers": { "apns-priority": "10", "apns-push-type": "alert" },
                "payload": {
                    "aps": {
                        "alert": { "title": title, "body": body },
                        "sound": "waiter_bell_chime.wav",
                        "category": "WAITER_CALL_BELL",
                        "interruption-level": "time-sensitive",
                        "content-available": 1
                    }
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;

    #[test]
    fn ring_payload_uses_android_data_only_high_priority_and_v2_alarm_channel() {
        let now = Utc::now();
        let call = TableWaiterCallRow {
            id: Uuid::now_v7(),
            store_id: Uuid::now_v7(),
            seat_id: Uuid::now_v7(),
            seat_label_snapshot: "Meja 01".into(),
            zone_area_snapshot: "Slow Bar Lantai 1".into(),
            reason_kind: "EXTRA_ORDER".into(),
            guest_note: Some("Tambah es".into()),
            guest_session_token: "tok".into(),
            status: "RINGING".into(),
            ring_count: 1,
            quick_reply_message: None,
            claimed_by_user_id: None,
            claimed_by_name: None,
            created_at: now,
            escalated_at: None,
            acknowledged_at: None,
            resolved_at: None,
            ack_latency_ms: None,
            total_resolution_ms: None,
            updated_at: now,
        };
        let settings = WaiterCallSettingsRow {
            store_id: call.store_id,
            is_enabled: true,
            default_quick_reply_message: "Baik, Ditunggu!".into(),
            secondary_quick_reply_message: "Mohon tunggu 2 menit".into(),
            escalation_timeout_sec: 45,
            cooldown_after_resolve_sec: 60,
            enforce_operating_hours: false,
            open_time_local: "08:00".into(),
            close_time_local: "23:00".into(),
            timezone_iana: "Asia/Jakarta".into(),
            require_geofence_check: false,
            store_lat: None,
            store_lng: None,
            max_geofence_meters: 150,
            ringtone_profile: "CAFE_BELL_CHIME".into(),
            mute_when_aod_kiosk_active: true,
            updated_at: now,
        };

        let payload = build_ring_payload(
            "fcm_tok_xyz",
            &call,
            &settings,
            "PANGGILAN Meja 01!",
            "Pesan Lagi",
            WaiterCallReason::ExtraOrder,
            false,
        );
        assert_eq!(payload["message"]["android"]["priority"], "HIGH");
        assert!(payload["message"]["android"]["notification"].is_null());
        assert_eq!(payload["message"]["data"]["type"], "WAITER_CALL_RING");
        assert_eq!(payload["message"]["data"]["channel_id"], "waiter_call_urgent_bell_v2");
        assert_eq!(payload["message"]["data"]["deep_link_path"], "/waiter-call");
    }
}
