use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct ResolveMapsLinkDto {
    pub maps_url: String,
    pub place_name_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedGooglePlaceDto {
    pub cafe_name: String,
    pub place_id: String,
    pub cid: Option<String>,
    pub direct_review_url: String,
    pub canonical_maps_url: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub rating: Option<f32>,
    pub reviews_count: Option<i32>,
    pub confidence: String,
    pub source_tier: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateReviewCardDto {
    pub cafe_display_name: String,
    pub original_maps_url: String,
    pub resolved_place_id: String,
    pub resolved_cid: Option<String>,
    pub direct_review_url: Option<String>,
    pub routing_mode: Option<String>,
    pub template_kind: Option<String>,
    pub size_preset_code: Option<String>,
    pub width_mm: Option<f32>,
    pub height_mm: Option<f32>,
    pub include_bleed_crop_marks: Option<bool>,
    pub design_config_json: Option<Value>,
    pub initial_google_rating: Option<f32>,
    pub initial_reviews_count: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateReviewCardDto {
    pub cafe_display_name: Option<String>,
    pub original_maps_url: Option<String>,
    pub resolved_place_id: Option<String>,
    pub resolved_cid: Option<String>,
    pub direct_review_url: Option<String>,
    pub routing_mode: Option<String>,
    pub template_kind: Option<String>,
    pub size_preset_code: Option<String>,
    pub width_mm: Option<f32>,
    pub height_mm: Option<f32>,
    pub include_bleed_crop_marks: Option<bool>,
    pub design_config_json: Option<Value>,
    pub initial_google_rating: Option<f32>,
    pub initial_reviews_count: Option<i32>,
}

#[derive(Debug, Serialize)]
pub struct ReviewCardDto {
    pub id: Uuid,
    pub cafe_display_name: String,
    pub original_maps_url: String,
    pub resolved_place_id: String,
    pub resolved_cid: Option<String>,
    pub direct_review_url: String,
    pub short_code: String,
    pub tracked_short_url: String,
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

#[derive(Debug, Serialize)]
pub struct ScanDailyPointDto {
    pub scan_date: NaiveDate,
    pub scans_count: i32,
}

#[derive(Debug, Serialize)]
pub struct ReviewCardAnalyticsDto {
    pub card_id: Uuid,
    pub serial_number: String,
    pub short_code: String,
    pub total_scans_count: i64,
    pub last_scanned_at: Option<DateTime<Utc>>,
    pub daily: Vec<ScanDailyPointDto>,
}
