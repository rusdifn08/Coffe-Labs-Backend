use axum::{extract::State, http::StatusCode, Json};

use crate::{
    core::{error::ApiResponse, extractors::AuthUser, AppState},
    modules::seller_store::{
        error::SellerStoreError,
        models::SellerStoreRow,
        services::seller_store_service,
        store_dto::{
            CreateSellerStoreRequest, SellerDashboardDto, UpdateSellerStoreSettingsRequest,
        },
    },
};

pub async fn get_dashboard(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> Result<Json<ApiResponse<SellerDashboardDto>>, SellerStoreError> {
    let dto = seller_store_service::get_dashboard(&state, &claims).await?;
    Ok(ApiResponse::ok("Dashboard Seller Center berhasil dimuat.", dto))
}

pub async fn create_store(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<CreateSellerStoreRequest>,
) -> Result<(StatusCode, Json<ApiResponse<SellerStoreRow>>), SellerStoreError> {
    let store = seller_store_service::create_store(&state, &claims, req).await?;
    Ok(ApiResponse::created("Toko Marketplace resmi berhasil dibuka!", store))
}

pub async fn update_settings(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<UpdateSellerStoreSettingsRequest>,
) -> Result<Json<ApiResponse<SellerStoreRow>>, SellerStoreError> {
    let store = seller_store_service::update_settings(&state, &claims, req).await?;
    Ok(ApiResponse::ok("Pengaturan Toko Marketplace berhasil disimpan.", store))
}
