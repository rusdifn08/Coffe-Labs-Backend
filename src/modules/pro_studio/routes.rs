use axum::{
    routing::{get, post},
    Router,
};

use crate::{
    core::AppState,
    modules::pro_studio::handlers::{barista_lab_handler, identity_studio_handler},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/pro-studio/identity",
            get(identity_studio_handler::get_my_identity)
                .put(identity_studio_handler::update_my_identity),
        )
        .route("/api/v1/pro-studio/media/sign", post(identity_studio_handler::sign_media))
        .route("/api/v1/pro-studio/grinders", get(barista_lab_handler::list_grinders))
        .route(
            "/api/v1/pro-studio/barista-lab",
            get(barista_lab_handler::get_barista_lab)
                .put(barista_lab_handler::update_barista_lab),
        )
        .route("/api/v1/pro-studio/scale-preview", post(barista_lab_handler::preview_scaled_recipe))
}
