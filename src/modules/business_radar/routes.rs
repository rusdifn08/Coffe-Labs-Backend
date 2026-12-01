use axum::{
    routing::{get, patch, post},
    Router,
};

use crate::{
    core::AppState,
    modules::business_radar::handlers::{business_radar_handler, radar_analytics_handler},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/business-radar/my-listing",
            get(business_radar_handler::get_my_listing)
                .put(business_radar_handler::upsert_my_listing),
        )
        .route(
            "/api/v1/business-radar/my-listing/toggle",
            patch(business_radar_handler::toggle_my_listing),
        )
        .route(
            "/api/v1/business-radar/check-nearby-claim",
            post(business_radar_handler::check_nearby_claim),
        )
        .route(
            "/api/v1/business-radar/media/sign",
            post(business_radar_handler::sign_media),
        )
        .route(
            "/api/v1/business-radar/admin/priority-places",
            get(business_radar_handler::admin_list_priority_places),
        )
        .route(
            "/api/v1/business-radar/track-event",
            post(radar_analytics_handler::track_event),
        )
}
