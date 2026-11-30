use chrono::{DateTime, NaiveDate, Utc};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct GoogleReviewQrCardRow {
    pub id: Uuid,
    #[allow(dead_code)]
    pub owner_user_id: Uuid,
    pub cafe_display_name: String,
    pub original_maps_url: String,
    pub resolved_place_id: String,
    pub resolved_cid: Option<String>,
    pub direct_review_url: String,
    pub short_code: String,
    pub serial_number: String,
    pub routing_mode: String,
    pub template_kind: String,
    pub size_preset_code: String,
    pub width_mm: f32,
    pub height_mm: f32,
    pub include_bleed_crop_marks: bool,
    pub design_config_json: Value,
    pub initial_google_rating: Option<f32>,
    pub initial_reviews_count: Option<i32>,
    pub total_scans_count: i64,
    pub last_scanned_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct ScanDailyStatRow {
    pub scan_date: NaiveDate,
    pub scans_count: i32,
}

#[derive(Debug, Clone, FromRow)]
pub struct RadarPlaceMatchRow {
    #[allow(dead_code)]
    pub name: String,
    pub external_place_id: Option<String>,
    #[allow(dead_code)]
    pub latitude: f64,
    #[allow(dead_code)]
    pub longitude: f64,
    pub rating: f32,
    pub reviews_count: i32,
}

pub fn sanitize_template_kind(raw: Option<&str>) -> &'static str {
    match raw.unwrap_or("").trim().to_ascii_uppercase().as_str() {
        "MINIMALIST_NFC_CARD" => "MINIMALIST_NFC_CARD",
        "ESPRESSO_LUXURY_DARK" => "ESPRESSO_LUXURY_DARK",
        "CAFE_TABLE_COMBO" => "CAFE_TABLE_COMBO",
        _ => "GOOGLE_QUAD_FRAME",
    }
}

pub fn sanitize_routing_mode(raw: Option<&str>) -> &'static str {
    match raw.unwrap_or("").trim().to_ascii_uppercase().as_str() {
        "TRACKED_SHORT_REDIRECT" => "TRACKED_SHORT_REDIRECT",
        _ => "DIRECT_GOOGLE_REVIEW",
    }
}
