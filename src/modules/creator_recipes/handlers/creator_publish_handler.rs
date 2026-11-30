use axum::{
    extract::{Path, State},
    Json,
};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    core::{error::ApiResponse, extractors::AuthUser, AppState},
    modules::creator_recipes::{
        dto::{
            CreatorMyRecipesResponseDto, PublishCreatorRecipeDto, RateCreatorRecipeDto,
            WorldRecipeItemDto,
        },
        error::CreatorRecipeError,
        services::creator_recipe_service,
    },
};

pub async fn publish_recipe(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<PublishCreatorRecipeDto>,
) -> Result<Json<ApiResponse<WorldRecipeItemDto>>, CreatorRecipeError> {
    let item = creator_recipe_service::publish_recipe(&state, claims.sub, req).await?;
    Ok(ApiResponse::ok("Resep berhasil diterbitkan ke ekosistem Coffee Labs.", item))
}

pub async fn list_my_recipes(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> Result<Json<ApiResponse<CreatorMyRecipesResponseDto>>, CreatorRecipeError> {
    let res = creator_recipe_service::list_my_recipes(&state, claims.sub).await?;
    Ok(ApiResponse::ok("Daftar resep kreator berhasil dimuat.", res))
}

pub async fn update_recipe(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<PublishCreatorRecipeDto>,
) -> Result<Json<ApiResponse<WorldRecipeItemDto>>, CreatorRecipeError> {
    let res = creator_recipe_service::update_recipe(&state, claims.sub, id, req).await?;
    Ok(ApiResponse::ok("Versi resep berhasil diperbarui.", res))
}

pub async fn archive_recipe(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, CreatorRecipeError> {
    creator_recipe_service::archive_recipe(&state, claims.sub, id).await?;
    Ok(ApiResponse::ok("Resep diarsipkan.", json!({ "archived": true })))
}

pub async fn rate_recipe(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<RateCreatorRecipeDto>,
) -> Result<Json<ApiResponse<Value>>, CreatorRecipeError> {
    creator_recipe_service::rate_recipe(&state, claims.sub, id, req).await?;
    Ok(ApiResponse::ok("Rating terverifikasi tersimpan.", json!({ "rated": true })))
}
