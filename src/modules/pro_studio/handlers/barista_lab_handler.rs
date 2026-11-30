use axum::{extract::State, Json};

use crate::{
    core::{error::ApiResponse, extractors::AuthUser, AppState},
    modules::pro_studio::{
        dto::{
            GrinderCatalogDto, ProBaristaLabSettingsDto, ScalePreviewRequestDto, ScaledRecipeDto,
            UpdateProBaristaLabDto,
        },
        error::ProStudioError,
        services::barista_lab_service,
    },
};

pub async fn list_grinders(
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<GrinderCatalogDto>>>, ProStudioError> {
    let list = barista_lab_service::list_grinders(&state).await?;
    Ok(ApiResponse::ok("Katalog kalibrasi grinder berhasil dimuat.", list))
}

pub async fn get_barista_lab(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> Result<Json<ApiResponse<ProBaristaLabSettingsDto>>, ProStudioError> {
    let cfg = barista_lab_service::get_settings(&state, claims.sub).await?;
    Ok(ApiResponse::ok("Pengaturan Pro Barista Lab berhasil dimuat.", cfg))
}

pub async fn update_barista_lab(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<UpdateProBaristaLabDto>,
) -> Result<Json<ApiResponse<ProBaristaLabSettingsDto>>, ProStudioError> {
    let cfg = barista_lab_service::update_settings(&state, claims.sub, req).await?;
    Ok(ApiResponse::ok("Pengaturan Pro Barista Lab tersimpan.", cfg))
}

pub async fn preview_scaled_recipe(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<ScalePreviewRequestDto>,
) -> Result<Json<ApiResponse<ScaledRecipeDto>>, ProStudioError> {
    let res = barista_lab_service::preview_scaled_recipe(&state, claims.sub, &req).await?;
    Ok(ApiResponse::ok("Kalkulasi Darcy dose scaler berhasil.", res))
}
