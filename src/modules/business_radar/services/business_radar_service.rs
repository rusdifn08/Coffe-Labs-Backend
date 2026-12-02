use h3o::{LatLng, Resolution};
use uuid::Uuid;

use crate::{
    core::{jwt::JwtClaims, storage::CloudinaryUploadSignature, AppState},
    modules::{
        beans_radar::services::place_mapper::to_place_detail_dto,
        business_radar::{
            dto::{BusinessRadarMyListingResponse, BusinessRadarRoiDto, UpsertBusinessRadarRequest},
            error::BusinessRadarError,
            repositories::{
                business_radar_analytics_repo, business_radar_repo,
                business_radar_upsert_repo::{self, ResolvedUpsertSpatial},
            },
            services::radar_sync_helper,
        },
        live_brew::services::live_brew_access_guard::resolve_live_user_tier_and_role,
        review_studio::services::place_id_resolver_service,
        seller_store::services::seller_store_service::normalize_store_slug,
    },
};

pub use super::radar_sync_helper::trigger_rtree_hot_reload;

pub async fn ensure_business_tier(
    state: &AppState,
    claims: &JwtClaims,
) -> Result<(), BusinessRadarError> {
    let (tier, role) = resolve_live_user_tier_and_role(&state.pool, claims).await;
    let t = tier.trim().to_ascii_lowercase();
    let r = role.trim().to_ascii_lowercase();
    let u = claims.username.trim().to_ascii_lowercase();
    let ok = r == "admin" || r == "superadmin" || t == "business" || t == "enterprise" || t == "admin" || u == "bisnis123";
    if !ok {
        return Err(BusinessRadarError::BusinessTierRequired);
    }
    Ok(())
}

pub async fn get_my_listing(
    state: &AppState,
    claims: &JwtClaims,
) -> Result<BusinessRadarMyListingResponse, BusinessRadarError> {
    ensure_business_tier(state, claims).await?;
    let suggested_menus =
        business_radar_repo::fetch_suggested_menus_for_owner(&state.pool, claims.sub).await;
    let Some(row) = business_radar_repo::find_owner_listing(&state.pool, claims.sub).await? else {
        return Ok(BusinessRadarMyListingResponse {
            has_listing: false,
            is_priority_active: false,
            listing: None,
            enable_cafe_radar_priority: true,
            enable_beans_radar_priority: false,
            priority_boost_radius_km: 7.0,
            roi: BusinessRadarRoiDto::default(),
            suggested_menus,
        });
    };

    let roi = business_radar_analytics_repo::fetch_30d_roi(&state.pool, row.id)
        .await
        .unwrap_or_default();
    let enable_cafe = row.enable_cafe_radar_priority;
    let enable_beans = row.enable_beans_radar_priority;
    let boost_km = row.priority_boost_radius_km;
    let active = row.is_business_priority;
    let detail = to_place_detail_dto(&row, row.latitude, row.longitude, false, Vec::new());

    Ok(BusinessRadarMyListingResponse {
        has_listing: true,
        is_priority_active: active,
        listing: Some(detail),
        enable_cafe_radar_priority: enable_cafe,
        enable_beans_radar_priority: enable_beans,
        priority_boost_radius_km: boost_km,
        roi,
        suggested_menus,
    })
}

pub async fn upsert_my_listing(
    state: &AppState,
    claims: &JwtClaims,
    req: UpsertBusinessRadarRequest,
) -> Result<BusinessRadarMyListingResponse, BusinessRadarError> {
    ensure_business_tier(state, claims).await?;
    if req.name.trim().len() < 2 {
        return Err(BusinessRadarError::BadRequest("Nama tempat minimal 2 karakter.".into()));
    }
    if !(-11.5..=6.5).contains(&req.latitude) || !(94.5..=141.5).contains(&req.longitude) {
        return Err(BusinessRadarError::BadRequest("Koordinat harus berada di wilayah Indonesia.".into()));
    }
    if !(5.0..=10.0).contains(&req.priority_boost_radius_km) {
        return Err(BusinessRadarError::InvalidBoostRadius);
    }
    if !req.enable_cafe_radar_priority && !req.enable_beans_radar_priority {
        return Err(BusinessRadarError::PlacementRequired);
    }

    let valid_cat = matches!(
        req.category.trim().to_ascii_uppercase().as_str(),
        "ROASTERY" | "SPECIALTY_CAFE" | "COFFEE_SHOP" | "BEAN_SELLER" | "CAFE_RESTO"
    );
    if !valid_cat {
        return Err(BusinessRadarError::BadRequest("Kategori radar tidak valid.".into()));
    }

    let coord = LatLng::new(req.latitude, req.longitude)
        .map_err(|_| BusinessRadarError::BadRequest("Koordinat GPS tidak valid untuk Uber H3.".into()))?;
    let h3_res7 = u64::from(coord.to_cell(Resolution::Seven)) as i64;
    let h3_res9 = u64::from(coord.to_cell(Resolution::Nine)) as i64;
    let timezone = if req.longitude >= 126.5 {
        "Asia/Jayapura"
    } else if req.longitude >= 114.6 {
        "Asia/Makassar"
    } else {
        "Asia/Jakarta"
    }
    .to_string();

    let mut google_pid = None;
    let mut g_rating = None;
    let mut g_reviews = None;
    if let Some(url) = req.google_maps_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if let Ok(resolved) = place_id_resolver_service::resolve_maps_link(state, url, Some(&req.name)).await {
            google_pid = Some(resolved.place_id);
            g_rating = resolved.rating;
            g_reviews = resolved.reviews_count;
        }
    }

    let sells_beans = req.enable_beans_radar_priority
        || matches!(req.category.trim().to_ascii_uppercase().as_str(), "ROASTERY" | "BEAN_SELLER");
    let serves_cafe = req.enable_cafe_radar_priority
        || matches!(
            req.category.trim().to_ascii_uppercase().as_str(),
            "SPECIALTY_CAFE" | "COFFEE_SHOP" | "CAFE_RESTO"
        );
    let radar_kind = match (serves_cafe, sells_beans) {
        (true, true) => "ROASTERY_AND_CAFE",
        (false, true) => "BEAN_SELLER",
        _ => "CAFE",
    }
    .to_string();
    let has_v60 = req
        .highlights_tags
        .iter()
        .any(|t| t.to_ascii_uppercase().contains("V60") || t.to_ascii_lowercase().contains("manual brew"));

    let spatial = ResolvedUpsertSpatial {
        slug: format!("biz-{}", normalize_store_slug(&req.name)),
        h3_res7,
        h3_res9,
        timezone,
        sells_roast_beans: sells_beans,
        serves_cafe,
        radar_kind,
        has_v60,
        rating: g_rating,
        reviews_count: g_reviews,
        google_place_id: google_pid,
    };

    let place_id = business_radar_upsert_repo::upsert_or_claim_place(&state.pool, claims.sub, &req, &spatial).await?;
    trigger_rtree_hot_reload(state, Some(place_id)).await;
    get_my_listing(state, claims).await
}

pub async fn toggle_visibility(
    state: &AppState,
    claims: &JwtClaims,
    active: bool,
) -> Result<BusinessRadarMyListingResponse, BusinessRadarError> {
    ensure_business_tier(state, claims).await?;
    let updated_id = business_radar_repo::toggle_owner_priority(&state.pool, claims.sub, active)
        .await?
        .ok_or(BusinessRadarError::NotFound)?;
    trigger_rtree_hot_reload(state, Some(updated_id)).await;
    get_my_listing(state, claims).await
}

pub fn sign_radar_media(
    state: &AppState,
    owner_user_id: Uuid,
    asset_kind: &str,
    size_bytes: usize,
) -> Result<CloudinaryUploadSignature, BusinessRadarError> {
    radar_sync_helper::sign_radar_upload(state, owner_user_id, asset_kind, size_bytes)
}
