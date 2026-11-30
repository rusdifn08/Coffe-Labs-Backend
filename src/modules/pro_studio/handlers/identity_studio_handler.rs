use axum::{extract::State, Json};

use crate::{
    core::{error::ApiResponse, extractors::AuthUser, storage::CloudinaryUploadSignature, AppState},
    modules::pro_studio::{
        dto::{AuthorIdentityBadgeDto, SignProMediaRequest, UpdateProProfileDto},
        error::ProStudioError,
        services::{barista_lab_service, identity_resolver_service},
    },
};

pub async fn get_my_identity(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> Result<Json<ApiResponse<AuthorIdentityBadgeDto>>, ProStudioError> {
    let data = identity_resolver_service::get_my_identity(&state, claims.sub).await?;
    Ok(ApiResponse::ok("Profil identitas Pro Studio berhasil dimuat.", data))
}

pub async fn update_my_identity(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<UpdateProProfileDto>,
) -> Result<Json<ApiResponse<AuthorIdentityBadgeDto>>, ProStudioError> {
    let data = identity_resolver_service::update_my_identity(&state, claims.sub, req).await?;
    Ok(ApiResponse::ok("Identitas Social Coffee berhasil diperbarui.", data))
}

pub async fn sign_media(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<SignProMediaRequest>,
) -> Result<Json<ApiResponse<CloudinaryUploadSignature>>, ProStudioError> {
    let sig = barista_lab_service::sign_pro_media(&state, claims.sub, &req).await?;
    Ok(ApiResponse::ok("Signature upload Pro Studio siap.", sig))
}
