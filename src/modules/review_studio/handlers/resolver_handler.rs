use axum::{
    extract::{Path, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};

use crate::core::{
    error::{ApiResponse, AppResult},
    extractors::AuthUser,
    AppState,
};
use crate::modules::review_studio::{
    dto::{ResolveMapsLinkDto, ResolvedGooglePlaceDto},
    error::ReviewStudioError,
    repositories::review_scan_repo,
    services::{place_id_resolver_service, review_card_service},
};

pub async fn resolve_maps_link(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<ResolveMapsLinkDto>,
) -> AppResult<Json<ApiResponse<ResolvedGooglePlaceDto>>> {
    review_card_service::ensure_business_or_admin(&state, &claims).await?;
    let dto = place_id_resolver_service::resolve_maps_link(
        &state,
        &req.maps_url,
        req.place_name_hint.as_deref(),
    )
    .await?;
    Ok(ApiResponse::ok(
        "Link Google Maps berhasil dikonversi menjadi Direct Review URL.",
        dto,
    ))
}

pub async fn redirect_short_code(
    State(state): State<AppState>,
    Path(short_code): Path<String>,
) -> AppResult<Response> {
    let (card_id, direct_url) = review_scan_repo::find_active_by_short_code(&state.pool, &short_code)
        .await?
        .ok_or(ReviewStudioError::CardNotFound)?;

    let bg_state = state.clone();
    tokio::spawn(async move {
        review_card_service::record_scan_background(bg_state, card_id).await;
    });

    Ok((
        StatusCode::FOUND,
        [
            (header::LOCATION, direct_url.as_str()),
            (header::CACHE_CONTROL, "no-store, max-age=0"),
        ],
    )
        .into_response())
}
