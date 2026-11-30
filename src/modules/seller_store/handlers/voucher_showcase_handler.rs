use axum::{extract::{Path, State}, http::StatusCode, Json};
use uuid::Uuid;

use crate::{
    core::{error::ApiResponse, extractors::AuthUser, AppState},
    modules::seller_store::{
        error::SellerStoreError,
        models::{SellerShowcaseRow, SellerVoucherRow},
        repositories::seller_showcase_voucher_repo,
        services::seller_store_service,
        store_dto::{CreateShowcaseRequest, CreateVoucherRequest},
    },
};

pub async fn list_showcases(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> Result<Json<ApiResponse<Vec<SellerShowcaseRow>>>, SellerStoreError> {
    let store = seller_store_service::require_my_store(&state, &claims).await?;
    let list = seller_showcase_voucher_repo::list_showcases(&state.pool, store.id).await?;
    Ok(ApiResponse::ok("Etalase toko berhasil dimuat.", list))
}

pub async fn create_showcase(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<CreateShowcaseRequest>,
) -> Result<(StatusCode, Json<ApiResponse<SellerShowcaseRow>>), SellerStoreError> {
    if req.name.trim().is_empty() {
        return Err(SellerStoreError::BadRequest("Nama etalase tidak boleh kosong.".to_string()));
    }
    let store = seller_store_service::require_my_store(&state, &claims).await?;
    let row = seller_showcase_voucher_repo::create_showcase(&state.pool, store.id, &req).await?;
    Ok(ApiResponse::created("Etalase toko berhasil ditambahkan.", row))
}

pub async fn delete_showcase(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(showcase_id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, SellerStoreError> {
    let store = seller_store_service::require_my_store(&state, &claims).await?;
    seller_showcase_voucher_repo::delete_showcase(&state.pool, store.id, showcase_id).await?;
    Ok(ApiResponse::ok("Etalase dihapus.", serde_json::json!({ "deleted": true })))
}

pub async fn list_vouchers(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> Result<Json<ApiResponse<Vec<SellerVoucherRow>>>, SellerStoreError> {
    let store = seller_store_service::require_my_store(&state, &claims).await?;
    let list = seller_showcase_voucher_repo::list_vouchers(&state.pool, store.id, false).await?;
    Ok(ApiResponse::ok("Daftar voucher toko berhasil dimuat.", list))
}

pub async fn create_voucher(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<CreateVoucherRequest>,
) -> Result<(StatusCode, Json<ApiResponse<SellerVoucherRow>>), SellerStoreError> {
    if req.voucher_code.trim().len() < 3 {
        return Err(SellerStoreError::BadRequest("Kode voucher minimal 3 karakter.".to_string()));
    }
    let store = seller_store_service::require_my_store(&state, &claims).await?;
    let row = seller_showcase_voucher_repo::create_voucher(&state.pool, store.id, &req).await?;
    Ok(ApiResponse::created("Voucher promo toko berhasil dibuat.", row))
}

pub async fn toggle_voucher(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(voucher_id): Path<Uuid>,
) -> Result<Json<ApiResponse<SellerVoucherRow>>, SellerStoreError> {
    let store = seller_store_service::require_my_store(&state, &claims).await?;
    let row = seller_showcase_voucher_repo::toggle_voucher(&state.pool, store.id, voucher_id).await?;
    Ok(ApiResponse::ok("Status voucher diperbarui.", row))
}

pub async fn delete_voucher(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(voucher_id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, SellerStoreError> {
    let store = seller_store_service::require_my_store(&state, &claims).await?;
    seller_showcase_voucher_repo::delete_voucher(&state.pool, store.id, voucher_id).await?;
    Ok(ApiResponse::ok("Voucher dihapus.", serde_json::json!({ "deleted": true })))
}

#[allow(dead_code)]
pub fn compute_voucher_discount_idr(
    discount_kind: &str,
    discount_value: i64,
    max_discount_cap_idr: Option<i64>,
    min_spend_idr: i64,
    subtotal_idr: i64,
) -> i64 {
    if subtotal_idr < min_spend_idr || subtotal_idr <= 0 || discount_value <= 0 {
        return 0;
    }
    if discount_kind.trim().eq_ignore_ascii_case("PERCENTAGE_BPS") {
        let pct_amount = (subtotal_idr * discount_value) / 10_000;
        let capped = match max_discount_cap_idr {
            Some(cap) if cap > 0 => pct_amount.min(cap),
            _ => pct_amount,
        };
        return capped.min(subtotal_idr);
    }
    discount_value.min(subtotal_idr)
}
