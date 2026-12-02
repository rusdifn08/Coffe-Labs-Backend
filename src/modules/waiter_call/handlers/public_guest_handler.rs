use std::{convert::Infallible, sync::Arc, time::Duration};

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    response::sse::{Event, KeepAlive, Sse},
    Json,
};
use chrono::Utc;
use futures_util::stream::Stream;
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::{
    core::{error::ApiResponse, AppState},
    modules::waiter_call::{
        dto::{
            PublicCancelRequest, PublicRingRequest, PublicRingResponse, PublicSeatResolveDto,
            WaiterCallPublicDto,
        },
        error::WaiterCallError,
        protocol::GuestSseEvent,
        repositories::{waiter_call_repo, waiter_settings_repo},
        services::{anti_prank_guard, waiter_dispatch_service},
    },
};

const PUBLIC_WEB_BASE: &str = "https://brewingcoffee.vercel.app";

pub async fn resolve_public_seat(
    State(state): State<AppState>,
    Path((cafe_slug, seat_slug)): Path<(String, String)>,
) -> Result<Json<ApiResponse<PublicSeatResolveDto>>, WaiterCallError> {
    let target = waiter_settings_repo::resolve_seat_by_slugs(&state.pool, &cafe_slug, &seat_slug)
        .await?
        .ok_or(WaiterCallError::SeatNotFound)?;
    let settings = waiter_settings_repo::get_or_create_settings(&state.pool, target.store_id).await?;
    let active_call = waiter_call_repo::find_active_call_for_seat(&state.pool, target.seat_id)
        .await?
        .map(|r| WaiterCallPublicDto::from_row(&r));

    let is_open_now = if settings.enforce_operating_hours {
        anti_prank_guard::is_within_operating_hours(
            &settings.open_time_local,
            &settings.close_time_local,
            &settings.timezone_iana,
            Utc::now(),
        )
    } else {
        true
    };

    let dto = PublicSeatResolveDto {
        store_id: target.store_id,
        seat_id: target.seat_id,
        live_brew_url: format!("{PUBLIC_WEB_BASE}/livebrew/{}/{}", target.cafe_slug, target.seat_slug),
        cafe_slug: target.cafe_slug,
        seat_slug: target.seat_slug,
        cafe_display_name: target.cafe_display_name,
        logo_url: target.logo_cloudinary_url,
        primary_color_hex: target.primary_color_hex,
        accent_color_hex: target.accent_color_hex,
        seat_label: target.seat_label,
        zone_area: target.zone_area,
        wifi_ssid: target.wifi_ssid,
        wifi_password: target.wifi_password,
        is_enabled: settings.is_enabled,
        is_open_now,
        require_geofence_check: settings.require_geofence_check,
        max_geofence_meters: settings.max_geofence_meters,
        cooldown_after_resolve_sec: settings.cooldown_after_resolve_sec,
        default_quick_reply_message: settings.default_quick_reply_message,
        active_call,
    };
    Ok(ApiResponse::ok("Data meja panggil waiters berhasil dimuat.", dto))
}

pub async fn ring_public_waiter(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PublicRingRequest>,
) -> Result<Json<ApiResponse<PublicRingResponse>>, WaiterCallError> {
    let raw_ip = extract_client_ip(&headers);
    let resp = waiter_dispatch_service::ring_table(&state, req, &raw_ip).await?;
    Ok(ApiResponse::ok("Panggilan waiters dikirim ke barista & staf kafe.", resp))
}

pub async fn cancel_public_call(
    State(state): State<AppState>,
    Path(call_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<PublicCancelRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, WaiterCallError> {
    let raw_ip = extract_client_ip(&headers);
    waiter_dispatch_service::cancel_by_guest(&state, call_id, &req.guest_session_token, &raw_ip).await?;
    Ok(ApiResponse::ok(
        "Panggilan waiters berhasil dibatalkan.",
        serde_json::json!({ "call_id": call_id, "cancelled": true }),
    ))
}

pub async fn stream_public_call_sse(
    State(state): State<AppState>,
    Path(call_id): Path<Uuid>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, WaiterCallError> {
    let row = waiter_call_repo::get_call_by_id(&state.pool, call_id)
        .await?
        .ok_or(WaiterCallError::NotFound)?;

    let mut sub = state.waiter_bell_hub.subscribe_guest(call_id);
    let (tx, rx) = mpsc::channel::<Arc<GuestSseEvent>>(64);
    let snapshot = WaiterCallPublicDto::from_row(&row);

    tokio::spawn(async move {
        let _ = tx.send(Arc::new(GuestSseEvent::Snapshot { call: snapshot })).await;
        while let Ok(ev) = sub.recv().await {
            if tx.send(ev).await.is_err() {
                break;
            }
        }
    });

    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        let frame = rx.recv().await?;
        let item = match serde_json::to_string(frame.as_ref()) {
            Ok(j) => Event::default().data(j),
            Err(_) => Event::default().comment("skip"),
        };
        Some((Ok(item), rx))
    });
    Ok(Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)).text("ping")))
}

fn extract_client_ip(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("anonymous-guest")
        .to_string()
}
