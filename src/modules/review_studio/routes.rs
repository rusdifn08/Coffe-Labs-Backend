use axum::{
    routing::{get, post, put},
    Router,
};

use crate::core::AppState;
use crate::modules::review_studio::handlers::{card_studio_handler, resolver_handler};

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/review-studio/resolve-maps-link",
            post(resolver_handler::resolve_maps_link),
        )
        .route(
            "/api/v1/review-studio/cards",
            get(card_studio_handler::list_cards).post(card_studio_handler::create_card),
        )
        .route(
            "/api/v1/review-studio/cards/{card_id}",
            put(card_studio_handler::update_card).delete(card_studio_handler::delete_card),
        )
        .route(
            "/api/v1/review-studio/cards/{card_id}/analytics",
            get(card_studio_handler::get_card_analytics),
        )
        .route("/r/{short_code}", get(resolver_handler::redirect_short_code))
}
