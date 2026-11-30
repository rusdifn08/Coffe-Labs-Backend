use axum::{extract::{Path, Query, State}, Json};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    core::{error::ApiResponse, extractors::AuthUser, AppState},
    modules::seller_store::{
        error::SellerStoreError,
        models::{PublicSellerStoreRow, SellerOrderRow},
        repositories::{seller_order_repo, seller_store_repo},
        services::seller_store_service,
        store_dto::{PublicStorefrontDto, ShipOrderRequest},
    },
};

#[derive(Debug, Deserialize)]
pub struct OrdersQuery {
    #[serde(default)]
    pub status: Option<String>,
}

pub async fn list_orders(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Query(q): Query<OrdersQuery>,
) -> Result<Json<ApiResponse<Vec<SellerOrderRow>>>, SellerStoreError> {
    let store = seller_store_service::require_my_store(&state, &claims).await?;
    let rows = seller_order_repo::list_store_orders(&state.pool, store.id, q.status.as_deref()).await?;
    Ok(ApiResponse::ok("Daftar pesanan toko berhasil dimuat.", rows))
}

pub async fn ship_order(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(order_id): Path<Uuid>,
    Json(req): Json<ShipOrderRequest>,
) -> Result<Json<ApiResponse<SellerOrderRow>>, SellerStoreError> {
    if req.tracking_resi_number.trim().is_empty() {
        return Err(SellerStoreError::BadRequest("Nomor resi wajib diisi.".to_string()));
    }
    let store = seller_store_service::require_my_store(&state, &claims).await?;
    let row = seller_order_repo::ship_order_with_resi(&state.pool, store.id, order_id, &req).await?;
    Ok(ApiResponse::ok("Resi pengiriman disimpan & status pesanan diperbarui.", row))
}

pub async fn cancel_order(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(order_id): Path<Uuid>,
) -> Result<Json<ApiResponse<SellerOrderRow>>, SellerStoreError> {
    let store = seller_store_service::require_my_store(&state, &claims).await?;
    let row = seller_order_repo::cancel_order(&state.pool, store.id, order_id).await?;
    Ok(ApiResponse::ok("Pesanan dibatalkan.", row))
}

pub async fn list_public_stores(
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<PublicSellerStoreRow>>>, SellerStoreError> {
    let stores = seller_store_repo::list_public_stores(&state.pool).await?;
    Ok(ApiResponse::ok("Daftar toko resmi marketplace dimuat.", stores))
}

pub async fn get_public_storefront(
    State(state): State<AppState>,
    Path(store_slug): Path<String>,
) -> Result<Json<ApiResponse<PublicStorefrontDto>>, SellerStoreError> {
    let dto = seller_store_service::get_public_storefront(&state, &store_slug).await?;
    Ok(ApiResponse::ok("Etalase toko berhasil dimuat.", dto))
}
