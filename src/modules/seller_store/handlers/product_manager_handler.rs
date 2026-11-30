use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use crate::{
    core::{error::ApiResponse, extractors::AuthUser, AppState},
    modules::seller_store::{
        error::SellerStoreError,
        models::SellerProductRow,
        product_dto::{
            QuickPriceStockRequest, SellerProductListQuery, SellerProductWithVariantsDto,
            UpdateProductLifecycleRequest, UpsertSellerProductRequest,
        },
        services::{seller_product_service, seller_store_service},
    },
};

pub async fn list_products(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Query(q): Query<SellerProductListQuery>,
) -> Result<Json<ApiResponse<Vec<SellerProductWithVariantsDto>>>, SellerStoreError> {
    let store = seller_store_service::require_my_store(&state, &claims).await?;
    let items = seller_product_service::list_products_with_variants(
        &state,
        store.id,
        q.status.as_deref(),
        q.search.as_deref(),
    )
    .await?;
    Ok(ApiResponse::ok("Daftar produk toko berhasil dimuat.", items))
}

pub async fn create_product(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<UpsertSellerProductRequest>,
) -> Result<(StatusCode, Json<ApiResponse<SellerProductWithVariantsDto>>), SellerStoreError> {
    let store = seller_store_service::require_my_store(&state, &claims).await?;
    let dto = seller_product_service::upsert_product(&state, &store, None, req).await?;
    Ok(ApiResponse::created("Produk berhasil ditambahkan ke toko.", dto))
}

pub async fn update_product(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(product_id): Path<Uuid>,
    Json(req): Json<UpsertSellerProductRequest>,
) -> Result<Json<ApiResponse<SellerProductWithVariantsDto>>, SellerStoreError> {
    let store = seller_store_service::require_my_store(&state, &claims).await?;
    let dto = seller_product_service::upsert_product(&state, &store, Some(product_id), req).await?;
    Ok(ApiResponse::ok("Detail produk berhasil diperbarui.", dto))
}

pub async fn duplicate_product(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(product_id): Path<Uuid>,
) -> Result<(StatusCode, Json<ApiResponse<SellerProductWithVariantsDto>>), SellerStoreError> {
    let store = seller_store_service::require_my_store(&state, &claims).await?;
    let dto = seller_product_service::duplicate_product(&state, &store, product_id).await?;
    Ok(ApiResponse::created("Produk diduplikasi ke draf toko.", dto))
}

pub async fn quick_price_stock(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(product_id): Path<Uuid>,
    Json(req): Json<QuickPriceStockRequest>,
) -> Result<Json<ApiResponse<SellerProductWithVariantsDto>>, SellerStoreError> {
    let store = seller_store_service::require_my_store(&state, &claims).await?;
    let dto = seller_product_service::quick_price_stock(&state, &store, product_id, req).await?;
    Ok(ApiResponse::ok("Harga & stok produk diperbarui instan.", dto))
}

pub async fn update_status(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(product_id): Path<Uuid>,
    Json(req): Json<UpdateProductLifecycleRequest>,
) -> Result<Json<ApiResponse<SellerProductRow>>, SellerStoreError> {
    let store = seller_store_service::require_my_store(&state, &claims).await?;
    let row = seller_product_service::change_status(&state, &store, product_id, &req.status).await?;
    Ok(ApiResponse::ok("Status produk berhasil diubah.", row))
}

pub async fn delete_product(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(product_id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, SellerStoreError> {
    let store = seller_store_service::require_my_store(&state, &claims).await?;
    seller_product_service::delete_product(&state, &store, product_id).await?;
    Ok(ApiResponse::ok(
        "Produk berhasil dihapus dari toko.",
        serde_json::json!({ "deleted": true, "id": product_id }),
    ))
}
