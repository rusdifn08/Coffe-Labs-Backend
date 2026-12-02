use axum::{
    extract::DefaultBodyLimit,
    routing::{get, post},
    Router,
};

use crate::{
    core::AppState,
    modules::voice_recipe::handlers::{personal_recipe_handler, voice_parse_handler},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/recipes/voice-parse",
            post(voice_parse_handler::parse_voice_audio)
                .layer(DefaultBodyLimit::max(1_048_576)),
        )
        .route(
            "/api/v1/recipes/voice-parse-text",
            post(voice_parse_handler::parse_voice_text),
        )
        .route(
            "/api/v1/recipes/voice-quota",
            get(voice_parse_handler::get_voice_quota),
        )
        .route(
            "/api/v1/recipes/personal",
            get(personal_recipe_handler::list_my_personal_recipes)
                .post(personal_recipe_handler::save_personal_recipe),
        )
}
