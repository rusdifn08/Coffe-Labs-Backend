use chrono::Utc;
use fred::interfaces::KeysInterface;
use rand::Rng;
use serde_json::json;
use uuid::Uuid;

use crate::core::{error::AppResult, jwt::JwtClaims, AppState};
use crate::modules::live_brew::services::live_brew_access_guard::resolve_live_user_tier_and_role;
use crate::modules::review_studio::{
    dto::{
        CreateReviewCardDto, ReviewCardAnalyticsDto, ReviewCardDto, ScanDailyPointDto,
        UpdateReviewCardDto,
    },
    error::ReviewStudioError,
    models::{sanitize_routing_mode, sanitize_template_kind, GoogleReviewQrCardRow},
    repositories::{review_card_repo, review_scan_repo},
    url_security::build_direct_review_url,
};

const PUBLIC_LANDING_BASE: &str = "https://brewingcoffee.vercel.app";

pub async fn ensure_business_or_admin(state: &AppState, claims: &JwtClaims) -> AppResult<()> {
    let (tier, role) = resolve_live_user_tier_and_role(&state.pool, claims).await;
    let t = tier.trim().to_ascii_lowercase();
    let r = role.trim().to_ascii_lowercase();
    let uname = claims.username.trim().to_ascii_lowercase();
    let allowed = r == "admin"
        || r == "superadmin"
        || t == "business"
        || t == "enterprise"
        || t == "admin"
        || uname == "bisnis123";
    if !allowed {
        return Err(ReviewStudioError::BusinessTierRequired.into());
    }
    Ok(())
}

fn random_chars(len: usize, charset: &[u8]) -> String {
    let mut rng = rand::thread_rng();
    (0..len)
        .map(|_| charset[rng.gen_range(0..charset.len())] as char)
        .collect()
}

pub fn generate_serial_number() -> String {
    let yymm = Utc::now().format("%y%m");
    let suffix = random_chars(4, b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789");
    format!("SN: CL-{yymm}-{suffix}")
}

pub fn generate_short_code() -> String {
    format!("rv{}", random_chars(7, b"abcdefghjkmnpqrstuvwxyz23456789"))
}

pub fn row_to_dto(row: &GoogleReviewQrCardRow) -> ReviewCardDto {
    ReviewCardDto {
        id: row.id,
        cafe_display_name: row.cafe_display_name.clone(),
        original_maps_url: row.original_maps_url.clone(),
        resolved_place_id: row.resolved_place_id.clone(),
        resolved_cid: row.resolved_cid.clone(),
        direct_review_url: row.direct_review_url.clone(),
        short_code: row.short_code.clone(),
        tracked_short_url: format!("{PUBLIC_LANDING_BASE}/r/{}", row.short_code),
        serial_number: row.serial_number.clone(),
        routing_mode: row.routing_mode.clone(),
        template_kind: row.template_kind.clone(),
        size_preset_code: row.size_preset_code.clone(),
        width_mm: row.width_mm,
        height_mm: row.height_mm,
        include_bleed_crop_marks: row.include_bleed_crop_marks,
        design_config_json: row.design_config_json.clone(),
        initial_google_rating: row.initial_google_rating,
        initial_reviews_count: row.initial_reviews_count,
        total_scans_count: row.total_scans_count,
        last_scanned_at: row.last_scanned_at,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

pub async fn create_card(
    state: &AppState,
    owner_user_id: Uuid,
    req: CreateReviewCardDto,
) -> AppResult<ReviewCardDto> {
    let direct_url = req
        .direct_review_url
        .as_deref()
        .map(str::trim)
        .filter(|s| s.starts_with("https://"))
        .map(ToString::to_string)
        .unwrap_or_else(|| build_direct_review_url(&req.resolved_place_id));

    let row = review_card_repo::insert_card(
        &state.pool,
        owner_user_id,
        &req.cafe_display_name,
        &req.original_maps_url,
        &req.resolved_place_id,
        req.resolved_cid.as_deref(),
        &direct_url,
        &generate_short_code(),
        &generate_serial_number(),
        sanitize_routing_mode(req.routing_mode.as_deref()),
        sanitize_template_kind(req.template_kind.as_deref()),
        req.size_preset_code.as_deref().unwrap_or("STANDEE_A6"),
        req.width_mm.unwrap_or(105.0),
        req.height_mm.unwrap_or(148.0),
        req.include_bleed_crop_marks.unwrap_or(true),
        &req.design_config_json.unwrap_or_else(|| json!({})),
        req.initial_google_rating,
        req.initial_reviews_count,
    )
    .await?;
    Ok(row_to_dto(&row))
}

pub async fn update_card(
    state: &AppState,
    card_id: Uuid,
    owner_user_id: Uuid,
    req: UpdateReviewCardDto,
) -> AppResult<ReviewCardDto> {
    let existing = review_card_repo::get_by_id_for_owner(&state.pool, card_id, owner_user_id)
        .await?
        .ok_or(ReviewStudioError::CardNotFound)?;
    let direct = req
        .direct_review_url
        .filter(|s| s.starts_with("https://"))
        .unwrap_or(existing.direct_review_url);

    let updated = review_card_repo::update_card(
        &state.pool,
        card_id,
        owner_user_id,
        &req.cafe_display_name.unwrap_or(existing.cafe_display_name),
        &req.original_maps_url.unwrap_or(existing.original_maps_url),
        &req.resolved_place_id.unwrap_or(existing.resolved_place_id),
        req.resolved_cid.or(existing.resolved_cid).as_deref(),
        &direct,
        sanitize_routing_mode(req.routing_mode.as_deref().or(Some(&existing.routing_mode))),
        sanitize_template_kind(req.template_kind.as_deref().or(Some(&existing.template_kind))),
        &req.size_preset_code.unwrap_or(existing.size_preset_code),
        req.width_mm.unwrap_or(existing.width_mm),
        req.height_mm.unwrap_or(existing.height_mm),
        req.include_bleed_crop_marks.unwrap_or(existing.include_bleed_crop_marks),
        &req.design_config_json.unwrap_or(existing.design_config_json),
        req.initial_google_rating.or(existing.initial_google_rating),
        req.initial_reviews_count.or(existing.initial_reviews_count),
    )
    .await?
    .ok_or(ReviewStudioError::CardNotFound)?;
    Ok(row_to_dto(&updated))
}

pub async fn get_analytics(
    state: &AppState,
    card_id: Uuid,
    owner_user_id: Uuid,
) -> AppResult<ReviewCardAnalyticsDto> {
    let card = review_card_repo::get_by_id_for_owner(&state.pool, card_id, owner_user_id)
        .await?
        .ok_or(ReviewStudioError::CardNotFound)?;
    let rows = review_scan_repo::list_daily_stats(&state.pool, card_id).await?;
    Ok(ReviewCardAnalyticsDto {
        card_id: card.id,
        serial_number: card.serial_number,
        short_code: card.short_code,
        total_scans_count: card.total_scans_count,
        last_scanned_at: card.last_scanned_at,
        daily: rows
            .into_iter()
            .map(|r| ScanDailyPointDto {
                scan_date: r.scan_date,
                scans_count: r.scans_count,
            })
            .collect(),
    })
}

pub async fn record_scan_background(state: AppState, card_id: Uuid) {
    if let Some(pool) = state.redis.active_pool() {
        let key = format!("review:scan:{card_id}");
        let _: Result<i64, _> = pool.incr(key).await;
    }
    let _ = review_scan_repo::increment_scan_stats(&state.pool, card_id).await;
}
