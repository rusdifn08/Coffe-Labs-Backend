use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::modules::marketplace::models::MarketplaceProductRow;
use crate::modules::seller_store::models::{
    PublicSellerStoreRow, RoasteryImportHint, SellerShowcaseRow, SellerStoreRow, SellerVoucherRow,
};

#[derive(Debug, Clone, Serialize, Default)]
pub struct SellerOrderCountersDto {
    pub to_ship_count: i64,
    pub shipping_count: i64,
    pub completed_count: i64,
    pub cancelled_count: i64,
    pub monthly_revenue_idr: i64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct SellerProductCountsDto {
    pub active_count: i64,
    pub out_of_stock_count: i64,
    pub archived_count: i64,
    pub draft_count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SellerDashboardDto {
    pub has_store: bool,
    pub store: Option<SellerStoreRow>,
    pub order_counters: SellerOrderCountersDto,
    pub product_counts: SellerProductCountsDto,
    pub showcases: Vec<SellerShowcaseRow>,
    pub vouchers: Vec<SellerVoucherRow>,
    pub roastery_hint: Option<RoasteryImportHint>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateSellerStoreRequest {
    pub store_name: String,
    #[serde(default)]
    pub store_description: String,
    pub logo_url: String,
    #[serde(default)]
    pub logo_cloudinary_public_id: Option<String>,
    #[serde(default)]
    pub logo_blurhash: Option<String>,
    #[serde(default)]
    pub logo_size_bytes: i32,
    #[serde(default)]
    pub banner_url: Option<String>,
    #[serde(default)]
    pub banner_cloudinary_public_id: Option<String>,
    #[serde(default)]
    pub banner_blurhash: Option<String>,
    #[serde(default)]
    pub banner_size_bytes: i32,
    pub city_origin: String,
    #[serde(default)]
    pub province: String,
    #[serde(default)]
    pub pickup_address: String,
    #[serde(default)]
    pub enabled_couriers: Vec<String>,
    #[serde(default)]
    pub allow_self_pickup: Option<bool>,
    #[serde(default)]
    pub linked_roastery_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateSellerStoreSettingsRequest {
    pub store_name: String,
    #[serde(default)]
    pub store_description: String,
    #[serde(default)]
    pub logo_url: Option<String>,
    #[serde(default)]
    pub logo_cloudinary_public_id: Option<String>,
    #[serde(default)]
    pub logo_blurhash: Option<String>,
    #[serde(default)]
    pub logo_size_bytes: Option<i32>,
    #[serde(default)]
    pub banner_url: Option<String>,
    #[serde(default)]
    pub banner_cloudinary_public_id: Option<String>,
    #[serde(default)]
    pub banner_blurhash: Option<String>,
    #[serde(default)]
    pub banner_size_bytes: Option<i32>,
    pub city_origin: String,
    #[serde(default)]
    pub province: String,
    #[serde(default)]
    pub pickup_address: String,
    #[serde(default)]
    pub whatsapp_cs: Option<String>,
    pub is_vacation_mode: bool,
    #[serde(default)]
    pub vacation_notice_text: String,
    #[serde(default)]
    pub operating_hours_summary: String,
    #[serde(default)]
    pub enabled_couriers: Vec<String>,
    pub allow_self_pickup: bool,
    pub default_preorder_days: i16,
    pub chat_auto_reply_enabled: bool,
    #[serde(default)]
    pub chat_auto_reply_message: String,
    #[serde(default)]
    pub chat_quick_replies: Vec<String>,
    #[serde(default)]
    pub payout_bank_name: Option<String>,
    #[serde(default)]
    pub payout_account_number: Option<String>,
    #[serde(default)]
    pub payout_account_holder: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateShowcaseRequest {
    pub name: String,
    #[serde(default)]
    pub display_order: i16,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateVoucherRequest {
    pub voucher_code: String,
    pub title: String,
    pub discount_kind: String,
    pub discount_value: i64,
    #[serde(default)]
    pub max_discount_cap_idr: Option<i64>,
    #[serde(default)]
    pub min_spend_idr: i64,
    #[serde(default = "default_quota")]
    pub usage_quota: i32,
    #[serde(default = "default_days")]
    pub valid_days: i64,
}

fn default_quota() -> i32 { 50 }
fn default_days() -> i64 { 30 }

#[derive(Debug, Clone, Deserialize)]
pub struct SignSellerMediaRequest {
    pub asset_kind: String,
    pub size_bytes: i32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ShipOrderRequest {
    pub tracking_resi_number: String,
    #[serde(default)]
    pub courier_code: Option<String>,
    #[serde(default)]
    pub seller_notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicStorefrontDto {
    pub store: PublicSellerStoreRow,
    pub showcases: Vec<SellerShowcaseRow>,
    pub vouchers: Vec<SellerVoucherRow>,
    pub products: Vec<MarketplaceProductRow>,
}
