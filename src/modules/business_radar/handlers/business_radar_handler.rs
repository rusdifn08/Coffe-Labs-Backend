use axum::{extract::State, Json};

use crate::{
    core::{error::ApiResponse, extractors::AuthUser, storage::CloudinaryUploadSignature, AppState},
    modules::business_radar::{
        dto::{
            BusinessRadarMyListingResponse, CheckNearbyClaimRequest, ClaimCandidateDto,
            SignRadarMediaRequest, ToggleBusinessRadarRequest, UpsertBusinessRadarRequest,
        },
        error::BusinessRadarError,
        services::{business_radar_service, claim_matcher_service},
    },
};

pub async fn get_my_listing(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> Result<Json<ApiResponse<BusinessRadarMyListingResponse>>, BusinessRadarError> {
    let data = business_radar_service::get_my_listing(&state, &claims).await?;
    Ok(ApiResponse::ok("Profil Business Radar berhasil dimuat.", data))
}

pub async fn upsert_my_listing(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<UpsertBusinessRadarRequest>,
) -> Result<Json<ApiResponse<BusinessRadarMyListingResponse>>, BusinessRadarError> {
    let data = business_radar_service::upsert_my_listing(&state, &claims, req).await?;
    Ok(ApiResponse::ok(
        "Listing Prioritas Cafe & Beans Radar aktif dan tersinkronisasi.",
        data,
    ))
}

pub async fn toggle_my_listing(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<ToggleBusinessRadarRequest>,
) -> Result<Json<ApiResponse<BusinessRadarMyListingResponse>>, BusinessRadarError> {
    let data =
        business_radar_service::toggle_visibility(&state, &claims, req.is_business_priority).await?;
    Ok(ApiResponse::ok("Status visibilitas prioritas radar diperbarui.", data))
}

pub async fn check_nearby_claim(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<CheckNearbyClaimRequest>,
) -> Result<Json<ApiResponse<Vec<ClaimCandidateDto>>>, BusinessRadarError> {
    business_radar_service::ensure_business_tier(&state, &claims).await?;
    let candidates = claim_matcher_service::find_claim_candidates(&state, claims.sub, &req).await?;
    Ok(ApiResponse::ok("Pencocokan klaim lokasi radius 60m selesai.", candidates))
}

pub async fn sign_media(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<SignRadarMediaRequest>,
) -> Result<Json<ApiResponse<CloudinaryUploadSignature>>, BusinessRadarError> {
    business_radar_service::ensure_business_tier(&state, &claims).await?;
    let sig = business_radar_service::sign_radar_media(
        &state,
        claims.sub,
        &req.asset_kind,
        req.size_bytes,
    )?;
    Ok(ApiResponse::ok("Signature upload media radar siap.", sig))
}

/// Admin audit: all places that currently have Business Priority switched on,
/// including whether each is effectively eligible (subscription still valid).
pub async fn admin_list_priority_places(
    State(state): State<AppState>,
    crate::core::extractors::AdminUser(_claims): crate::core::extractors::AdminUser,
) -> crate::core::error::AppResult<Json<ApiResponse<serde_json::Value>>> {
    let rows =
        crate::modules::beans_radar::repositories::radar_place_repo::list_all_priority_places(
            &state.pool,
        )
        .await?;
    let now = chrono::Utc::now().timestamp();
    let items: Vec<serde_json::Value> = rows
        .iter()
        .map(|r| {
            serde_json::json!({
                "id": r.id,
                "name": r.name,
                "category": r.category,
                "city": r.city_kabupaten,
                "latitude": r.latitude,
                "longitude": r.longitude,
                "owner_business_user_id": r.owner_business_user_id,
                "badge_label": r.priority_badge_label,
                "boost_radius_km": r.priority_boost_radius_km,
                "cafe_radar": r.enable_cafe_radar_priority,
                "beans_radar": r.enable_beans_radar_priority,
                "subscription_valid_until_epoch": r.subscription_valid_until_epoch,
                "effectively_active": r.is_business_priority && now <= r.subscription_valid_until_epoch,
            })
        })
        .collect();
    let total = items.len();
    Ok(ApiResponse::ok(
        "Daftar prioritas Cafe & Beans Radar aktif.",
        serde_json::json!({ "total": total, "items": items }),
    ))
}
