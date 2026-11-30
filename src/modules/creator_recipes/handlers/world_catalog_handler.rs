use axum::{
    extract::{Query, State},
    Json,
};

use crate::{
    core::{error::ApiResponse, extractors::OptionalAuthUser, AppState},
    modules::creator_recipes::{
        dto::{WorldRecipeItemDto, WorldRecipeQuery},
        error::CreatorRecipeError,
        services::world_catalog_service,
    },
};

pub async fn list_world_recipes(
    State(state): State<AppState>,
    OptionalAuthUser(opt_claims): OptionalAuthUser,
    Query(query): Query<WorldRecipeQuery>,
) -> Result<Json<ApiResponse<Vec<WorldRecipeItemDto>>>, CreatorRecipeError> {
    let viewer_id = opt_claims.map(|c| c.sub);
    let items = world_catalog_service::list_world_recipes(&state, viewer_id, query).await?;
    Ok(ApiResponse::ok("Katalog World Recipes kreator berhasil dimuat.", items))
}
