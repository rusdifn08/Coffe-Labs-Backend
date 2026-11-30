use axum::{
    routing::{get, post, put},
    Router,
};

use crate::{
    core::AppState,
    modules::creator_recipes::handlers::{creator_publish_handler, world_catalog_handler},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/creator-recipes/publish", post(creator_publish_handler::publish_recipe))
        .route("/api/v1/creator-recipes/mine", get(creator_publish_handler::list_my_recipes))
        .route(
            "/api/v1/creator-recipes/{id}",
            put(creator_publish_handler::update_recipe)
                .delete(creator_publish_handler::archive_recipe),
        )
        .route("/api/v1/creator-recipes/{id}/rate", post(creator_publish_handler::rate_recipe))
        .route("/api/v1/world-recipes", get(world_catalog_handler::list_world_recipes))
}
