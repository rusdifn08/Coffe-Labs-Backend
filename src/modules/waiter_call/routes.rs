use axum::{
    routing::{get, post},
    Router,
};

use crate::{
    core::AppState,
    modules::waiter_call::handlers::{
        business_waiter_handler, business_ws_handler, public_guest_handler,
        settings_analytics_handler,
    },
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/waiter-call/public/resolve/{cafe_slug}/{seat_slug}",
            get(public_guest_handler::resolve_public_seat),
        )
        .route(
            "/api/v1/waiter-call/public/ring",
            post(public_guest_handler::ring_public_waiter),
        )
        .route(
            "/api/v1/waiter-call/public/{call_id}/cancel",
            post(public_guest_handler::cancel_public_call),
        )
        .route(
            "/api/v1/waiter-call/public/stream/{call_id}",
            get(public_guest_handler::stream_public_call_sse),
        )
        .route(
            "/api/v1/waiter-call/business/ws",
            get(business_ws_handler::waiter_business_ws),
        )
        .route(
            "/api/v1/waiter-call/business/active-calls",
            get(business_waiter_handler::list_active_calls),
        )
        .route(
            "/api/v1/waiter-call/{call_id}/ack",
            post(business_waiter_handler::ack_call),
        )
        .route(
            "/api/v1/waiter-call/{call_id}/resolve",
            post(business_waiter_handler::resolve_call),
        )
        .route(
            "/api/v1/waiter-call/business/test-ring",
            post(business_waiter_handler::test_ring),
        )
        .route(
            "/api/v1/waiter-call/business/settings",
            get(settings_analytics_handler::get_settings)
                .put(settings_analytics_handler::update_settings),
        )
        .route(
            "/api/v1/waiter-call/business/analytics",
            get(settings_analytics_handler::get_analytics),
        )
}
