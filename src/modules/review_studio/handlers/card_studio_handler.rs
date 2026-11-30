use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use crate::core::{
    error::{ApiResponse, AppResult},
    extractors::AuthUser,
    AppState,
};
use crate::modules::review_studio::{
    dto::{CreateReviewCardDto, ReviewCardAnalyticsDto, ReviewCardDto, UpdateReviewCardDto},
    error::ReviewStudioError,
    repositories::review_card_repo,
    services::review_card_service,
};

pub async fn list_cards(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> AppResult<Json<ApiResponse<Vec<ReviewCardDto>>>> {
    review_card_service::ensure_business_or_admin(&state, &claims).await?;
    let rows = review_card_repo::list_by_owner(&state.pool, claims.sub).await?;
    let dtos = rows.iter().map(review_card_service::row_to_dto).collect();
    Ok(ApiResponse::ok(
        "Daftar kartu stiker Google Review berhasil dimuat.",
        dtos,
    ))
}

pub async fn create_card(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<CreateReviewCardDto>,
) -> AppResult<(StatusCode, Json<ApiResponse<ReviewCardDto>>)> {
    review_card_service::ensure_business_or_admin(&state, &claims).await?;
    let dto = review_card_service::create_card(&state, claims.sub, req).await?;
    Ok(ApiResponse::created(
        "Desain stiker & kartu QR Google Review berhasil disimpan.",
        dto,
    ))
}

pub async fn update_card(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(card_id): Path<Uuid>,
    Json(req): Json<UpdateReviewCardDto>,
) -> AppResult<Json<ApiResponse<ReviewCardDto>>> {
    review_card_service::ensure_business_or_admin(&state, &claims).await?;
    let dto = review_card_service::update_card(&state, card_id, claims.sub, req).await?;
    Ok(ApiResponse::ok(
        "Desain stiker & kartu QR Google Review berhasil diperbarui.",
        dto,
    ))
}

pub async fn delete_card(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(card_id): Path<Uuid>,
) -> AppResult<Json<ApiResponse<bool>>> {
    review_card_service::ensure_business_or_admin(&state, &claims).await?;
    let deleted = review_card_repo::soft_delete_card(&state.pool, card_id, claims.sub).await?;
    if !deleted {
        return Err(ReviewStudioError::CardNotFound.into());
    }
    Ok(ApiResponse::ok(
        "Kartu stiker Google Review telah dihapus.",
        true,
    ))
}

pub async fn get_card_analytics(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(card_id): Path<Uuid>,
) -> AppResult<Json<ApiResponse<ReviewCardAnalyticsDto>>> {
    review_card_service::ensure_business_or_admin(&state, &claims).await?;
    let dto = review_card_service::get_analytics(&state, card_id, claims.sub).await?;
    Ok(ApiResponse::ok(
        "Statistik scan stiker QR Google Review dimuat.",
        dto,
    ))
}
