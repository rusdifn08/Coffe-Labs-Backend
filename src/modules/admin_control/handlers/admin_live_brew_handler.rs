use axum::{extract::State, Json};

use crate::{
    core::{
        error::{ApiResponse, AppResult},
        AppState,
    },
    modules::admin_control::{
        dto::ControlSnapshotDto,
        live_brew_dto::{required_tier_display, UpdateLiveBrewConfigDto},
        middleware::admin_role_guard::RequireAdminUser,
        services::live_brew_config_mutation_service,
    },
};

pub async fn update_live_brew_config(
    admin: RequireAdminUser,
    State(state): State<AppState>,
    Json(req): Json<UpdateLiveBrewConfigDto>,
) -> AppResult<Json<ApiResponse<ControlSnapshotDto>>> {
    let snap = live_brew_config_mutation_service::update_live_brew_config(
        &state,
        admin.user_id,
        &admin.admin_label,
        req,
    )
    .await?;
    let cfg = &snap.live_brew_config;
    Ok(ApiResponse::ok(
        format!(
            "Hak akses Live Brew (Siaran: {} • Studio Meja: {}) disiarkan real-time ke semua perangkat.",
            required_tier_display(&cfg.broadcast_min_tier),
            required_tier_display(&cfg.table_qr_studio_min_tier),
        ),
        snap,
    ))
}
