use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::modules::seller_store::models::{SellerProductRow, SellerVariantRow};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GalleryAssetInput {
    pub url: String,
    #[serde(default)]
    pub public_id: Option<String>,
    #[serde(default)]
    pub blurhash: Option<String>,
    #[serde(default)]
    pub size_bytes: i32,
    #[serde(default)]
    pub order: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SellerVariantInput {
    #[serde(default = "default_weight")]
    pub weight_grams: i32,
    #[serde(default = "default_grind")]
    pub grind_option: String,
    #[serde(default = "default_label")]
    pub variant_label: String,
    #[serde(default)]
    pub sku_code: Option<String>,
    pub price_idr: i64,
    #[serde(default)]
    pub original_price_idr: Option<i64>,
    #[serde(default)]
    pub stock_qty: i32,
    #[serde(default = "default_weight")]
    pub shipping_weight_grams: i32,
    #[serde(default)]
    pub variant_image_url: Option<String>,
}

fn default_weight() -> i32 { 250 }
fn default_grind() -> String { "Biji Utuh (Whole Bean)".to_string() }
fn default_label() -> String { "Standar".to_string() }

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertSellerProductRequest {
    pub title: String,
    #[serde(default = "default_category")]
    pub category: String,
    #[serde(default)]
    pub showcase_id: Option<Uuid>,
    #[serde(default)]
    pub origin_region: String,
    #[serde(default)]
    pub altitude_masl: String,
    #[serde(default = "default_process")]
    pub post_harvest_process: String,
    #[serde(default = "default_roast")]
    pub roast_level: String,
    #[serde(default)]
    pub tasting_notes: Vec<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_weight")]
    pub base_weight_grams: i32,
    pub price_idr: i64,
    #[serde(default)]
    pub original_price_idr: Option<i64>,
    #[serde(default)]
    pub stock_qty: i32,
    pub primary_image_url: String,
    #[serde(default)]
    pub primary_cloudinary_public_id: Option<String>,
    #[serde(default)]
    pub primary_image_blurhash: Option<String>,
    #[serde(default)]
    pub primary_image_size_bytes: i32,
    #[serde(default)]
    pub gallery_assets: Vec<GalleryAssetInput>,
    #[serde(default)]
    pub publish_immediately: bool,
    #[serde(default)]
    pub has_variants: bool,
    #[serde(default)]
    pub variant_axes: serde_json::Value,
    #[serde(default)]
    pub variants: Vec<SellerVariantInput>,
    #[serde(default = "default_weight")]
    pub shipping_weight_grams: i32,
    #[serde(default)]
    pub is_preorder_fresh_roast: bool,
    #[serde(default)]
    pub preorder_days: i16,
    #[serde(default)]
    pub seller_sku_code: Option<String>,
}

fn default_category() -> String { "Single Origin".to_string() }
fn default_process() -> String { "Washed".to_string() }
fn default_roast() -> String { "Medium".to_string() }

#[derive(Debug, Clone, Deserialize)]
pub struct QuickVariantPriceStockPatch {
    pub variant_id: Uuid,
    pub price_idr: i64,
    pub stock_qty: i32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct QuickPriceStockRequest {
    pub price_idr: i64,
    pub stock_qty: i32,
    #[serde(default)]
    pub original_price_idr: Option<i64>,
    #[serde(default)]
    pub variants: Vec<QuickVariantPriceStockPatch>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateProductLifecycleRequest {
    pub status: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SellerProductListQuery {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub search: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SellerProductWithVariantsDto {
    #[serde(flatten)]
    pub product: SellerProductRow,
    pub variants: Vec<SellerVariantRow>,
}
