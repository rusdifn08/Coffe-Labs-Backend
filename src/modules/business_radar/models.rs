use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow, Default)]
pub struct BusinessRadarRoiAggregateRow {
    pub impressions_count: i64,
    pub detail_clicks_count: i64,
    pub route_clicks_count: i64,
    pub whatsapp_clicks_count: i64,
}

#[derive(Debug, Clone, FromRow)]
pub struct NearbyClaimDbRow {
    pub id: Uuid,
    pub name: String,
    pub full_address: String,
    pub city_kabupaten: String,
    pub rating: f32,
    pub reviews_count: i32,
    pub owner_business_user_id: Option<Uuid>,
}

#[derive(Debug, Clone, FromRow)]
pub struct ImportableMenuRow {
    pub name: String,
    pub category: String,
    pub price_idr: i64,
}
