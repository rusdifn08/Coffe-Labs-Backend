use axum::{extract::State, Json};

use crate::{
    core::{error::{ApiResponse, AppResult}, extractors::AuthUser, AppState},
    modules::waiter_call::{
        dto::{UpdateWaiterCallSettingsRequest, WaiterCallAnalyticsDto, WaiterCallSettingsDto},
        handlers::business_waiter_handler::resolve_business_store_id,
        repositories::{waiter_call_repo, waiter_settings_repo},
    },
};

pub async fn get_settings(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> AppResult<Json<ApiResponse<WaiterCallSettingsDto>>> {
    let store_id = resolve_business_store_id(&state, &claims).await?;
    let row = waiter_settings_repo::get_or_create_settings(&state.pool, store_id).await?;
    Ok(ApiResponse::ok(
        "Pengaturan QR Panggil Waiters berhasil dimuat.",
        WaiterCallSettingsDto::from(&row),
    ))
}

pub async fn update_settings(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<UpdateWaiterCallSettingsRequest>,
) -> AppResult<Json<ApiResponse<WaiterCallSettingsDto>>> {
    let store_id = resolve_business_store_id(&state, &claims).await?;
    let row = waiter_settings_repo::upsert_settings(&state.pool, store_id, &req).await?;
    Ok(ApiResponse::ok(
        "Pengaturan QR Panggil Waiters berhasil diperbarui.",
        WaiterCallSettingsDto::from(&row),
    ))
}

pub async fn get_analytics(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> AppResult<Json<ApiResponse<WaiterCallAnalyticsDto>>> {
    let store_id = resolve_business_store_id(&state, &claims).await?;
    let row = waiter_call_repo::fetch_today_analytics(&state.pool, store_id).await?;
    let dto = WaiterCallAnalyticsDto {
        total_calls_today: row.total_calls_today,
        active_calls_now: row.active_calls_now,
        escalated_calls_today: row.escalated_calls_today,
        resolved_calls_today: row.resolved_calls_today,
        avg_ack_latency_ms: row.avg_ack_latency_ms.unwrap_or(0.0).round() as i64,
        avg_resolution_ms: row.avg_resolution_ms.unwrap_or(0.0).round() as i64,
        fastest_ack_ms: row.fastest_ack_ms,
    };
    Ok(ApiResponse::ok("Analitik SLA panggil waiters berhasil dimuat.", dto))
}
