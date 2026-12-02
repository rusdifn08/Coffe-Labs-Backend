use std::sync::Arc;

use chrono::Utc;
use rand::Rng;
use uuid::Uuid;

use crate::{
    core::AppState,
    modules::waiter_call::{
        dto::{
            PublicRingRequest, PublicRingResponse, WaiterCallItemDto, WaiterCallPublicDto,
        },
        error::WaiterCallError,
        models::WaiterCallReason,
        protocol::{GuestSseEvent, WaiterWsFrame},
        repositories::{waiter_call_repo, waiter_settings_repo},
        services::{anti_prank_guard, waiter_fcm_service},
    },
};
pub use crate::modules::waiter_call::services::waiter_action_service::*;

pub fn random_session_token() -> String {
    let mut rng = rand::thread_rng();
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    (0..32)
        .map(|_| CHARS[rng.gen_range(0..CHARS.len())] as char)
        .collect()
}

pub async fn ring_table(
    state: &AppState,
    req: PublicRingRequest,
    raw_ip: &str,
) -> Result<PublicRingResponse, WaiterCallError> {
    let ip_hash = anti_prank_guard::hash_ip(raw_ip);
    anti_prank_guard::check_ip_rate_limit(&state.waiter_bell_hub, &ip_hash)?;

    let target = waiter_settings_repo::resolve_seat_by_slugs(
        &state.pool,
        &req.cafe_slug,
        &req.seat_slug,
    )
    .await?
    .ok_or(WaiterCallError::SeatNotFound)?;

    let settings = waiter_settings_repo::get_or_create_settings(&state.pool, target.store_id).await?;
    if !settings.is_enabled {
        return Err(WaiterCallError::ServiceDisabled);
    }
    if settings.enforce_operating_hours
        && !anti_prank_guard::is_within_operating_hours(
            &settings.open_time_local,
            &settings.close_time_local,
            &settings.timezone_iana,
            Utc::now(),
        )
    {
        return Err(WaiterCallError::ClosedOperatingHours {
            open: settings.open_time_local,
            close: settings.close_time_local,
        });
    }
    anti_prank_guard::check_geofence(&settings, req.guest_lat, req.guest_lng)?;

    let mut replaced_acknowledged = false;
    if let Some(existing) = waiter_call_repo::find_active_call_for_seat(&state.pool, target.seat_id).await? {
        if existing.status == "RINGING" || existing.status == "ESCALATED_URGENT" {
            let updated = waiter_call_repo::bump_ring_count(&state.pool, existing.id).await?;
            let is_urgent = updated.status == "ESCALATED_URGENT";
            state.waiter_bell_hub.broadcast_store(
                updated.store_id,
                Arc::new(WaiterWsFrame::IncomingTableCall {
                    call: WaiterCallItemDto::from_row(&updated),
                }),
            );
            tokio::spawn(waiter_fcm_service::dispatch_ring_push(
                state.clone(),
                target.owner_user_id,
                updated.clone(),
                settings.clone(),
                is_urgent,
            ));
            let call_dto = WaiterCallPublicDto::from_row(&updated);
            return Ok(PublicRingResponse {
                sse_stream_url: format!("/api/v1/waiter-call/public/stream/{}", call_dto.id),
                guest_session_token: updated.guest_session_token,
                call: call_dto,
                is_existing_call: true,
            });
        } else if existing.status == "ACKNOWLEDGED" {
            // Tutup panggilan sebelumnya yang sudah direspons agar panggilan baru bisa berbunyi normal.
            if let Ok(Some(resolved_row)) =
                waiter_call_repo::resolve_call(&state.pool, existing.id, existing.store_id).await
            {
                let resolved_at = resolved_row.resolved_at.unwrap_or_else(Utc::now);
                state.waiter_bell_hub.broadcast_store(
                    resolved_row.store_id,
                    Arc::new(WaiterWsFrame::CallResolved {
                        call_id: resolved_row.id,
                        resolved_at,
                    }),
                );
                state.waiter_bell_hub.broadcast_guest(
                    resolved_row.id,
                    Arc::new(GuestSseEvent::Resolved {
                        call_id: resolved_row.id,
                        resolved_at,
                    }),
                );
                replaced_acknowledged = true;
            }
        } else {
            let call_dto = WaiterCallPublicDto::from_row(&existing);
            return Ok(PublicRingResponse {
                sse_stream_url: format!("/api/v1/waiter-call/public/stream/{}", call_dto.id),
                guest_session_token: existing.guest_session_token,
                call: call_dto,
                is_existing_call: true,
            });
        }
    }

    if !replaced_acknowledged {
        anti_prank_guard::check_cooldown(
            &state.pool,
            state.redis.active_pool().as_ref(),
            target.seat_id,
            settings.cooldown_after_resolve_sec,
        )
        .await?;
    }

    let call_id = Uuid::now_v7();
    let token = req
        .guest_session_token
        .as_deref()
        .map(str::trim)
        .filter(|s| s.len() >= 12)
        .map(|s| s.chars().take(64).collect())
        .unwrap_or_else(random_session_token);
    let reason = req
        .reason_kind
        .as_deref()
        .map(WaiterCallReason::from_lossy)
        .unwrap_or(WaiterCallReason::GeneralAssistance);
    let note = req
        .guest_note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(160).collect::<String>());

    let row = waiter_call_repo::insert_call(
        &state.pool,
        call_id,
        target.store_id,
        target.seat_id,
        &target.seat_label,
        &target.zone_area,
        reason.as_str(),
        note.as_deref(),
        &token,
        &ip_hash,
    )
    .await?;

    let ws_item = WaiterCallItemDto::from_row(&row);
    let pub_dto = WaiterCallPublicDto::from_row(&row);
    state.waiter_bell_hub.broadcast_store(
        row.store_id,
        Arc::new(WaiterWsFrame::IncomingTableCall { call: ws_item }),
    );
    state.waiter_bell_hub.broadcast_guest(
        row.id,
        Arc::new(GuestSseEvent::Ringing { call: pub_dto.clone() }),
    );
    tokio::spawn(waiter_fcm_service::dispatch_ring_push(
        state.clone(),
        target.owner_user_id,
        row,
        settings,
        false,
    ));

    Ok(PublicRingResponse {
        sse_stream_url: format!("/api/v1/waiter-call/public/stream/{call_id}"),
        guest_session_token: token,
        call: pub_dto,
        is_existing_call: false,
    })
}
