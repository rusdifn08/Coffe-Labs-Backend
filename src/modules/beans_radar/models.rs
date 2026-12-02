use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

pub use crate::modules::beans_radar::spatial_node::{
    CompactNodeDbRow, CompactSpatialNode, PRIORITY_SCOPE_BEANS, PRIORITY_SCOPE_CAFE,
};

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct CoffeeRadarPlaceRow {
    pub id: Uuid,
    pub external_source: String,
    pub linked_roastery_id: Option<Uuid>,
    pub owner_business_user_id: Option<Uuid>,
    pub slug: String,
    pub name: String,
    pub category: String,
    pub sub_categories: Value,
    pub latitude: f64,
    pub longitude: f64,
    pub h3_res7: i64,
    pub h3_res9: i64,
    pub full_address: String,
    pub district_kecamatan: String,
    pub city_kabupaten: String,
    pub province: String,
    pub timezone: String,
    pub rating: f32,
    pub reviews_count: i32,
    pub bayesian_score: f32,
    pub price_level: Option<i16>,
    pub opening_hours_json: Value,
    pub is_24_hours: bool,
    pub sells_roast_beans: bool,
    pub has_manual_brew_v60: bool,
    pub featured_bean_summary: Option<String>,
    pub phone_number: Option<String>,
    pub whatsapp_number: Option<String>,
    pub instagram_handle: Option<String>,
    pub website_url: Option<String>,
    pub google_maps_url: Option<String>,
    pub thumbnail_url: Option<String>,
    pub is_verified_partner: bool,
    pub is_business_priority: bool,
    pub priority_boost_radius_km: f32,
    pub enable_cafe_radar_priority: bool,
    pub enable_beans_radar_priority: bool,
    pub priority_badge_label: String,
    /// Dual-scope kind: 'CAFE' | 'BEAN_SELLER' | 'ROASTERY_AND_CAFE'.
    pub radar_kind: String,
    /// Mirror kolom `serves_cafe` agar client bisa menyaring scope dengan benar.
    pub serves_cafe: bool,
    pub logo_url: Option<String>,
    pub logo_cloudinary_public_id: Option<String>,
    pub logo_blurhash: Option<String>,
    pub gallery_photos_json: Value,
    pub featured_menus_json: Value,
    pub highlights_tags_json: Value,
    pub custom_tagline: Option<String>,
    pub app_visitor_promo_text: Option<String>,
    pub google_review_place_id: Option<String>,
    pub description_about: String,
    pub subscription_valid_until_epoch: i64,
    pub last_verified_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct RoasteryLineupPreviewRow {
    pub id: Uuid,
    pub name: String,
    pub origin: String,
    pub roast_profile: String,
    pub process: String,
    pub tasting_notes: String,
    pub price_100g_label: String,
    pub price_200g_label: String,
    pub bag_image_url: Option<String>,
    pub badge: Option<String>,
}
