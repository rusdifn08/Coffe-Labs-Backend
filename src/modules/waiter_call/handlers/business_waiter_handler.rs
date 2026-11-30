use axum::{extract::{Path, State}, Json};
use uuid::Uuid;

use crate::{
    core::{error::{ApiResponse, AppError}, extractors::AuthUser, jwt::JwtClaims, AppState},
    modules::{
        live_brew::{
            address_cipher::encode_static_table_code,
            mirror_protocol::CafeSeatKind,
            repositories::branding_seat_repo,
            services::table_order_kds_service::ensure_default_branding,
        },
        review_studio::services::review_card_service::ensure_business_or_admin,
        waiter_call::{
            dto::{AckCallRequest, ResolveCallRequest, TestRingRequest, WaiterCallItemDto},
            error::WaiterCallError,
            repositories::{waiter_call_repo, waiter_settings_repo},
            services::waiter_dispatch_service,
        },
    },
};

pub async fn resolve_business_store_id(
    state: &AppState,
    claims: &JwtClaims,
) -> Result<Uuid, AppError> {
    ensure_business_or_admin(state, claims).await?;
    let branding = ensure_default_branding(&state.pool, claims.sub, &claims.username)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(branding.store_id)
}

pub async fn list_active_calls(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> Result<Json<ApiResponse<Vec<WaiterCallItemDto>>>, AppError> {
    let store_id = resolve_business_store_id(&state, &claims).await?;
    let rows = waiter_call_repo::list_active_calls_for_store(&state.pool, store_id).await?;
    let list = rows.iter().map(WaiterCallItemDto::from_row).collect();
    Ok(ApiResponse::ok("Daftar panggilan meja aktif berhasil dimuat.", list))
}

pub async fn ack_call(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(call_id): Path<Uuid>,
    Json(req): Json<AckCallRequest>,
) -> Result<Json<ApiResponse<WaiterCallItemDto>>, WaiterCallError> {
    let store_id = resolve_business_store_id(&state, &claims)
        .await
        .map_err(|_| WaiterCallError::Forbidden)?;
    let staff = req
        .staff_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            if claims.username.trim().is_empty() {
                "Barista".to_string()
            } else {
                claims.username.clone()
            }
        });
    let dto = waiter_dispatch_service::acknowledge_call(
        &state,
        store_id,
        call_id,
        claims.sub,
        staff,
        req.quick_reply_message,
    )
    .await?;
    Ok(ApiResponse::ok("Respon cepat dikirim ke pelanggan.", dto))
}

pub async fn resolve_call(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(call_id): Path<Uuid>,
    Json(_req): Json<ResolveCallRequest>,
) -> Result<Json<ApiResponse<WaiterCallItemDto>>, WaiterCallError> {
    let store_id = resolve_business_store_id(&state, &claims)
        .await
        .map_err(|_| WaiterCallError::Forbidden)?;
    let dto = waiter_dispatch_service::resolve_call(&state, store_id, call_id).await?;
    Ok(ApiResponse::ok("Panggilan meja ditandai selesai dilayani.", dto))
}

pub async fn test_ring(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<TestRingRequest>,
) -> Result<Json<ApiResponse<WaiterCallItemDto>>, AppError> {
    let store_id = resolve_business_store_id(&state, &claims).await?;
    let mut seats = branding_seat_repo::list_seats_for_store(&state.pool, store_id)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;
    if seats.is_empty() {
        let seq_seed: u64 = (chrono::Utc::now().timestamp_micros().unsigned_abs() % 80_000_000_000) + 100;
        let fallback = encode_static_table_code(seq_seed, state.config.jwt_secret_str());
        let created = branding_seat_repo::create_or_upsert_seat(
            &state.pool,
            store_id,
            CafeSeatKind::Meja,
            "Meja 01",
            "meja-01",
            "Indoor",
            2,
            &fallback,
        )
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;
        seats.push(created);
    }
    let seat = req
        .seat_id
        .and_then(|id| seats.iter().find(|s| s.id == id))
        .unwrap_or(&seats[0]);
    let owner_id = waiter_settings_repo::fetch_store_owner(&state.pool, store_id)
        .await?
        .map(|(uid, _)| uid)
        .unwrap_or(claims.sub);
    let dto = waiter_dispatch_service::trigger_test_ring(
        &state,
        store_id,
        owner_id,
        seat.seat_label.clone(),
        seat.id,
        seat.zone_area.clone(),
    )
    .await?;
    Ok(ApiResponse::ok("Uji bel meja terkirim ke semua perangkat kafe.", dto))
}
