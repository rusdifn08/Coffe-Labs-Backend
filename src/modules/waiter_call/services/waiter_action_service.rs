use std::sync::Arc;

use chrono::Utc;
use uuid::Uuid;

use crate::{
    core::AppState,
    modules::waiter_call::{
        dto::WaiterCallItemDto,
        error::WaiterCallError,
        models::WaiterCallReason,
        protocol::{GuestSseEvent, WaiterWsFrame},
        repositories::{waiter_call_repo, waiter_settings_repo},
        services::{anti_prank_guard, waiter_dispatch_service::random_session_token, waiter_fcm_service},
    },
};

pub async fn acknowledge_call(
    state: &AppState,
    store_id: Uuid,
    call_id: Uuid,
    user_id: Uuid,
    staff_name: String,
    custom_reply: Option<String>,
) -> Result<WaiterCallItemDto, WaiterCallError> {
    let settings = waiter_settings_repo::get_or_create_settings(&state.pool, store_id).await?;
    let reply_msg = custom_reply
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(160).collect::<String>())
        .unwrap_or(settings.default_quick_reply_message);

    let claimed = waiter_call_repo::atomic_claim_ack(
        &state.pool,
        call_id,
        store_id,
        user_id,
        &staff_name,
        &reply_msg,
    )
    .await?;

    let row = match claimed {
        Some(r) => r,
        None => {
            let existing = waiter_call_repo::get_call_by_id(&state.pool, call_id)
                .await?
                .ok_or(WaiterCallError::NotFound)?;
            let by = existing.claimed_by_name.unwrap_or_else(|| "Barista lain".to_string());
            return Err(WaiterCallError::AlreadyClaimed { claimed_by: by });
        }
    };

    let ack_at = row.acknowledged_at.unwrap_or_else(Utc::now);
    state.waiter_bell_hub.broadcast_store(
        store_id,
        Arc::new(WaiterWsFrame::CallClaimedStopRing {
            call_id,
            claimed_by_name: staff_name.clone(),
            quick_reply_message: reply_msg.clone(),
            acknowledged_at: ack_at,
            ack_latency_ms: row.ack_latency_ms.unwrap_or(0),
        }),
    );
    state.waiter_bell_hub.broadcast_guest(
        call_id,
        Arc::new(GuestSseEvent::Acknowledged {
            call_id,
            quick_reply_message: reply_msg,
            claimed_by_name: staff_name.clone(),
            acknowledged_at: ack_at,
        }),
    );
    if let Ok(Some((owner_id, _))) = waiter_settings_repo::fetch_store_owner(&state.pool, store_id).await {
        tokio::spawn(waiter_fcm_service::dispatch_stop_ring_push(
            state.clone(),
            owner_id,
            call_id,
            staff_name,
        ));
    }
    Ok(WaiterCallItemDto::from_row(&row))
}

pub async fn resolve_call(
    state: &AppState,
    store_id: Uuid,
    call_id: Uuid,
) -> Result<WaiterCallItemDto, WaiterCallError> {
    let settings = waiter_settings_repo::get_or_create_settings(&state.pool, store_id).await?;
    let row = waiter_call_repo::resolve_call(&state.pool, call_id, store_id)
        .await?
        .ok_or(WaiterCallError::NotFound)?;

    anti_prank_guard::set_cooldown(
        state.redis.active_pool().as_ref(),
        row.seat_id,
        settings.cooldown_after_resolve_sec,
    )
    .await;

    let resolved_at = row.resolved_at.unwrap_or_else(Utc::now);
    state.waiter_bell_hub.broadcast_store(
        store_id,
        Arc::new(WaiterWsFrame::CallResolved { call_id, resolved_at }),
    );
    state.waiter_bell_hub.broadcast_guest(
        call_id,
        Arc::new(GuestSseEvent::Resolved { call_id, resolved_at }),
    );
    if let Ok(Some((owner_id, _))) = waiter_settings_repo::fetch_store_owner(&state.pool, store_id).await {
        tokio::spawn(waiter_fcm_service::dispatch_stop_ring_push(
            state.clone(),
            owner_id,
            call_id,
            row.claimed_by_name.clone().unwrap_or_else(|| "Barista".to_string()),
        ));
    }
    Ok(WaiterCallItemDto::from_row(&row))
}

pub async fn cancel_by_guest(
    state: &AppState,
    call_id: Uuid,
    token: &str,
    raw_ip: &str,
) -> Result<(), WaiterCallError> {
    let ip_hash = anti_prank_guard::hash_ip(raw_ip);
    let row = waiter_call_repo::cancel_by_guest(&state.pool, call_id, token.trim(), &ip_hash)
        .await?
        .ok_or(WaiterCallError::InvalidToken)?;

    state.waiter_bell_hub.broadcast_store(
        row.store_id,
        Arc::new(WaiterWsFrame::CallCancelledByGuest { call_id }),
    );
    state.waiter_bell_hub.broadcast_guest(
        call_id,
        Arc::new(GuestSseEvent::Cancelled { call_id }),
    );
    if let Ok(Some((owner_id, _))) = waiter_settings_repo::fetch_store_owner(&state.pool, row.store_id).await {
        tokio::spawn(waiter_fcm_service::dispatch_stop_ring_push(
            state.clone(),
            owner_id,
            call_id,
            "Tamu membatalkan".to_string(),
        ));
    }
    Ok(())
}

pub async fn trigger_test_ring(
    state: &AppState,
    store_id: Uuid,
    owner_user_id: Uuid,
    seat_label: String,
    seat_id: Uuid,
    zone_area: String,
) -> Result<WaiterCallItemDto, WaiterCallError> {
    let call_id = Uuid::now_v7();
    let row = waiter_call_repo::insert_call(
        &state.pool,
        call_id,
        store_id,
        seat_id,
        &seat_label,
        &zone_area,
        WaiterCallReason::GeneralAssistance.as_str(),
        Some("Uji Bel Panggil Waiters (Simulasi)"),
        &random_session_token(),
        "test-ring",
    )
    .await?;
    let item = WaiterCallItemDto::from_row(&row);
    state.waiter_bell_hub.broadcast_store(
        store_id,
        Arc::new(WaiterWsFrame::IncomingTableCall { call: item.clone() }),
    );
    let settings = waiter_settings_repo::get_or_create_settings(&state.pool, store_id).await?;
    tokio::spawn(waiter_fcm_service::dispatch_ring_push(
        state.clone(),
        owner_user_id,
        row,
        settings,
        false,
    ));
    Ok(item)
}
