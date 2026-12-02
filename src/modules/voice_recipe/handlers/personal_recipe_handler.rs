use axum::{extract::State, http::StatusCode, response::IntoResponse, Json};
use serde_json::json;

use crate::{
    core::{extractors::AuthUser, AppState},
    modules::voice_recipe::{
        dto::SavePersonalRecipeDto, error::VoiceRecipeError, repositories::voice_recipe_repo,
    },
};

pub async fn save_personal_recipe(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<SavePersonalRecipeDto>,
) -> Result<impl IntoResponse, VoiceRecipeError> {
    if req.title.trim().len() < 2 {
        return Err(VoiceRecipeError::Validation("Judul resep minimal 2 karakter.".into()));
    }
    let saved = voice_recipe_repo::insert_personal_recipe(&state.pool, claims.sub, &req).await?;
    Ok((StatusCode::CREATED, Json(json!({ "success": true, "data": saved }))))
}

pub async fn list_my_personal_recipes(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> Result<impl IntoResponse, VoiceRecipeError> {
    let items = voice_recipe_repo::list_personal_recipes(&state.pool, claims.sub).await?;
    Ok((StatusCode::OK, Json(json!({ "success": true, "data": items }))))
}
