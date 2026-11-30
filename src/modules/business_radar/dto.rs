use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::modules::beans_radar::dto::{
    RadarFeaturedMenuDto, RadarGalleryPhotoDto, RadarPlaceDetailDto,
};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BusinessRadarRoiDto {
    pub impressions_30d: i64,
    pub detail_clicks_30d: i64,
    pub route_clicks_30d: i64,
    pub whatsapp_clicks_30d: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportableMenuDto {
    pub name: String,
    pub category: String,
    pub price_idr: i64,
    pub is_best_seller: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessRadarMyListingResponse {
    pub has_listing: bool,
    pub is_priority_active: bool,
    pub listing: Option<RadarPlaceDetailDto>,
    pub enable_cafe_radar_priority: bool,
    pub enable_beans_radar_priority: bool,
    pub priority_boost_radius_km: f32,
    pub roi: BusinessRadarRoiDto,
    pub suggested_menus: Vec<ImportableMenuDto>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertBusinessRadarRequest {
    pub claim_existing_place_id: Option<Uuid>,
    pub name: String,
    pub category: String,
    pub latitude: f64,
    pub longitude: f64,
    pub full_address: String,
    #[serde(default)]
    pub district_kecamatan: String,
    #[serde(default)]
    pub city_kabupaten: String,
    #[serde(default = "default_province")]
    pub province: String,
    #[serde(default = "default_true")]
    pub is_business_priority: bool,
    #[serde(default = "default_true")]
    pub enable_cafe_radar_priority: bool,
    #[serde(default)]
    pub enable_beans_radar_priority: bool,
    #[serde(default = "default_radius")]
    pub priority_boost_radius_km: f32,
    pub priority_badge_label: Option<String>,
    pub logo_url: Option<String>,
    pub logo_cloudinary_public_id: Option<String>,
    pub logo_blurhash: Option<String>,
    #[serde(default)]
    pub gallery_photos: Vec<RadarGalleryPhotoDto>,
    #[serde(default)]
    pub featured_menus: Vec<RadarFeaturedMenuDto>,
    #[serde(default)]
    pub highlights_tags: Vec<String>,
    pub custom_tagline: Option<String>,
    pub app_visitor_promo_text: Option<String>,
    pub google_maps_url: Option<String>,
    pub whatsapp_number: Option<String>,
    pub instagram_handle: Option<String>,
    pub website_url: Option<String>,
    #[serde(default)]
    pub description_about: String,
    pub opening_hours_json: Option<serde_json::Value>,
    #[serde(default)]
    pub is_24_hours: bool,
}

fn default_province() -> String {
    "Indonesia".to_string()
}

fn default_true() -> bool {
    true
}

fn default_radius() -> f32 {
    7.0
}

#[derive(Debug, Clone, Deserialize)]
pub struct ToggleBusinessRadarRequest {
    pub is_business_priority: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CheckNearbyClaimRequest {
    pub latitude: f64,
    pub longitude: f64,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClaimCandidateDto {
    pub place_id: Uuid,
    pub name: String,
    pub full_address: String,
    pub city_kabupaten: String,
    pub rating: f32,
    pub reviews_count: i32,
    pub distance_meters: f64,
    pub name_similarity: f64,
    pub already_claimed_by_other: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TrackRadarEventRequest {
    pub place_id: Uuid,
    pub event_type: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SignRadarMediaRequest {
    pub asset_kind: String,
    pub size_bytes: usize,
}
