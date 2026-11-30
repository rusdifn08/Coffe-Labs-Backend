use axum::{extract::State, Json};

use crate::{
    core::{error::ApiResponse, extractors::AuthUser, storage::CloudinaryUploadSignature, AppState},
    modules::seller_store::{
        error::SellerStoreError,
        services::{cloudinary_gc_service, seller_store_service},
        store_dto::SignSellerMediaRequest,
    },
};

pub async fn sign_media_upload(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<SignSellerMediaRequest>,
) -> Result<Json<ApiResponse<CloudinaryUploadSignature>>, SellerStoreError> {
    seller_store_service::ensure_business_access(&state, &claims).await?;
    let store_id = match seller_store_service::require_my_store(&state, &claims).await {
        Ok(s) => s.id,
        Err(_) => claims.sub,
    };
    let sig = cloudinary_gc_service::sign_seller_upload(
        &state,
        store_id,
        &req.asset_kind,
        req.size_bytes,
    )?;
    Ok(ApiResponse::ok("Signature upload foto terkompresi siap digunakan.", sig))
}
