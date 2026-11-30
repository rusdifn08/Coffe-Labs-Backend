use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::modules::review_studio::{error::ReviewStudioError, models::GoogleReviewQrCardRow};

const CARD_COLS: &str = r#"
    id, owner_user_id, cafe_display_name, original_maps_url,
    resolved_place_id, resolved_cid, direct_review_url, short_code, serial_number,
    routing_mode::text AS routing_mode, template_kind::text AS template_kind,
    size_preset_code, width_mm, height_mm, include_bleed_crop_marks,
    design_config_json, initial_google_rating, initial_reviews_count,
    total_scans_count, last_scanned_at, created_at, updated_at
"#;

pub async fn list_by_owner(
    pool: &PgPool,
    owner_user_id: Uuid,
) -> Result<Vec<GoogleReviewQrCardRow>, ReviewStudioError> {
    let q = format!(
        "SELECT {CARD_COLS} FROM google_review_qr_cards WHERE owner_user_id = $1 AND is_active = TRUE ORDER BY updated_at DESC LIMIT 60"
    );
    Ok(sqlx::query_as::<_, GoogleReviewQrCardRow>(&q)
        .bind(owner_user_id)
        .fetch_all(pool)
        .await?)
}

pub async fn get_by_id_for_owner(
    pool: &PgPool,
    card_id: Uuid,
    owner_user_id: Uuid,
) -> Result<Option<GoogleReviewQrCardRow>, ReviewStudioError> {
    let q = format!(
        "SELECT {CARD_COLS} FROM google_review_qr_cards WHERE id = $1 AND owner_user_id = $2 AND is_active = TRUE"
    );
    Ok(sqlx::query_as::<_, GoogleReviewQrCardRow>(&q)
        .bind(card_id)
        .bind(owner_user_id)
        .fetch_optional(pool)
        .await?)
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_card(
    pool: &PgPool,
    owner_user_id: Uuid,
    cafe_display_name: &str,
    original_maps_url: &str,
    resolved_place_id: &str,
    resolved_cid: Option<&str>,
    direct_review_url: &str,
    short_code: &str,
    serial_number: &str,
    routing_mode: &str,
    template_kind: &str,
    size_preset_code: &str,
    width_mm: f32,
    height_mm: f32,
    include_bleed_crop_marks: bool,
    design_config_json: &Value,
    initial_google_rating: Option<f32>,
    initial_reviews_count: Option<i32>,
) -> Result<GoogleReviewQrCardRow, ReviewStudioError> {
    let q = format!(
        r#"INSERT INTO google_review_qr_cards (
            id, owner_user_id, cafe_display_name, original_maps_url,
            resolved_place_id, resolved_cid, direct_review_url, short_code,
            serial_number, routing_mode, template_kind, size_preset_code,
            width_mm, height_mm, include_bleed_crop_marks, design_config_json,
            initial_google_rating, initial_reviews_count
        ) VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9,
            $10::review_qr_routing_mode, $11::review_card_template_kind,
            $12, $13, $14, $15, $16, $17, $18
        ) RETURNING {CARD_COLS}"#
    );
    Ok(sqlx::query_as::<_, GoogleReviewQrCardRow>(&q)
        .bind(Uuid::now_v7())
        .bind(owner_user_id)
        .bind(cafe_display_name.trim())
        .bind(original_maps_url.trim())
        .bind(resolved_place_id.trim())
        .bind(resolved_cid)
        .bind(direct_review_url.trim())
        .bind(short_code)
        .bind(serial_number)
        .bind(routing_mode)
        .bind(template_kind)
        .bind(size_preset_code)
        .bind(width_mm.clamp(35.0, 420.0))
        .bind(height_mm.clamp(35.0, 594.0))
        .bind(include_bleed_crop_marks)
        .bind(design_config_json)
        .bind(initial_google_rating)
        .bind(initial_reviews_count)
        .fetch_one(pool)
        .await?)
}

#[allow(clippy::too_many_arguments)]
pub async fn update_card(
    pool: &PgPool,
    card_id: Uuid,
    owner_user_id: Uuid,
    cafe_display_name: &str,
    original_maps_url: &str,
    resolved_place_id: &str,
    resolved_cid: Option<&str>,
    direct_review_url: &str,
    routing_mode: &str,
    template_kind: &str,
    size_preset_code: &str,
    width_mm: f32,
    height_mm: f32,
    include_bleed_crop_marks: bool,
    design_config_json: &Value,
    initial_google_rating: Option<f32>,
    initial_reviews_count: Option<i32>,
) -> Result<Option<GoogleReviewQrCardRow>, ReviewStudioError> {
    let q = format!(
        r#"UPDATE google_review_qr_cards SET
            cafe_display_name = $3,
            original_maps_url = $4,
            resolved_place_id = $5,
            resolved_cid = $6,
            direct_review_url = $7,
            routing_mode = $8::review_qr_routing_mode,
            template_kind = $9::review_card_template_kind,
            size_preset_code = $10,
            width_mm = $11,
            height_mm = $12,
            include_bleed_crop_marks = $13,
            design_config_json = $14,
            initial_google_rating = $15,
            initial_reviews_count = $16,
            updated_at = NOW()
        WHERE id = $1 AND owner_user_id = $2 AND is_active = TRUE
        RETURNING {CARD_COLS}"#
    );
    Ok(sqlx::query_as::<_, GoogleReviewQrCardRow>(&q)
        .bind(card_id)
        .bind(owner_user_id)
        .bind(cafe_display_name.trim())
        .bind(original_maps_url.trim())
        .bind(resolved_place_id.trim())
        .bind(resolved_cid)
        .bind(direct_review_url.trim())
        .bind(routing_mode)
        .bind(template_kind)
        .bind(size_preset_code)
        .bind(width_mm.clamp(35.0, 420.0))
        .bind(height_mm.clamp(35.0, 594.0))
        .bind(include_bleed_crop_marks)
        .bind(design_config_json)
        .bind(initial_google_rating)
        .bind(initial_reviews_count)
        .fetch_optional(pool)
        .await?)
}

pub async fn soft_delete_card(
    pool: &PgPool,
    card_id: Uuid,
    owner_user_id: Uuid,
) -> Result<bool, ReviewStudioError> {
    let res = sqlx::query(
        "UPDATE google_review_qr_cards SET is_active = FALSE, updated_at = NOW() WHERE id = $1 AND owner_user_id = $2 AND is_active = TRUE",
    )
    .bind(card_id)
    .bind(owner_user_id)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}
