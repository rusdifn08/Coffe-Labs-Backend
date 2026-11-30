use sqlx::PgPool;
use uuid::Uuid;

use crate::modules::marketplace::models::MarketplaceProductRow;
use crate::modules::seller_store::{
    error::SellerStoreError,
    models::{SellerProductRow, SellerVariantRow},
    store_dto::SellerProductCountsDto,
};

pub const SELECT_PRODUCT_COLS: &str = r#"
    id, seller_store_id, showcase_id, sku_slug, title, category,
    origin_region, altitude_masl, post_harvest_process, roast_level,
    tasting_notes, description, base_weight_grams, price_idr, original_price_idr,
    discount_pct, stock_qty, sold_count, avg_rating, primary_image_url,
    primary_cloudinary_public_id, primary_image_blurhash, primary_image_size_bytes,
    gallery_assets_json, lifecycle_status::text AS lifecycle_status,
    has_variants, variant_axes_json, min_price_idr, max_price_idr,
    shipping_weight_grams, is_preorder_fresh_roast, preorder_days,
    seller_sku_code, created_at, updated_at
"#;

pub async fn list_seller_products(
    pool: &PgPool,
    store_id: Uuid,
    status_filter: Option<&str>,
    search: Option<&str>,
) -> Result<Vec<SellerProductRow>, SellerStoreError> {
    let status = status_filter
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("ALL"))
        .map(str::to_ascii_uppercase);
    let search_pat = search
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{s}%"));

    let sql = format!(
        "SELECT {SELECT_PRODUCT_COLS} FROM marketplace_products
         WHERE seller_store_id = $1
           AND ($2::text IS NULL OR lifecycle_status::text = $2)
           AND ($3::text IS NULL OR title ILIKE $3 OR origin_region ILIKE $3)
         ORDER BY updated_at DESC, created_at DESC LIMIT 100"
    );
    Ok(sqlx::query_as::<_, SellerProductRow>(&sql)
        .bind(store_id)
        .bind(status)
        .bind(search_pat)
        .fetch_all(pool)
        .await?)
}

pub async fn find_seller_product(
    pool: &PgPool,
    store_id: Uuid,
    product_id: Uuid,
) -> Result<Option<SellerProductRow>, SellerStoreError> {
    let sql = format!(
        "SELECT {SELECT_PRODUCT_COLS} FROM marketplace_products
         WHERE id = $1 AND seller_store_id = $2"
    );
    Ok(sqlx::query_as::<_, SellerProductRow>(&sql)
        .bind(product_id)
        .bind(store_id)
        .fetch_optional(pool)
        .await?)
}

pub async fn list_variants_for_products(
    pool: &PgPool,
    product_ids: &[Uuid],
) -> Result<Vec<SellerVariantRow>, SellerStoreError> {
    if product_ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(sqlx::query_as::<_, SellerVariantRow>(
        r#"SELECT id, product_id, weight_grams, grind_option, variant_label,
                  sku_code, price_idr, original_price_idr, stock_qty,
                  shipping_weight_grams, variant_image_url, is_active
           FROM marketplace_product_variants
           WHERE product_id = ANY($1) AND is_active = TRUE
           ORDER BY weight_grams ASC, price_idr ASC"#,
    )
    .bind(product_ids)
    .fetch_all(pool)
    .await?)
}

pub async fn fetch_product_counts(
    pool: &PgPool,
    store_id: Uuid,
) -> Result<SellerProductCountsDto, SellerStoreError> {
    let row = sqlx::query_as::<_, (i64, i64, i64, i64)>(
        r#"SELECT
            COUNT(*) FILTER (WHERE lifecycle_status = 'ACTIVE'),
            COUNT(*) FILTER (WHERE lifecycle_status = 'OUT_OF_STOCK'),
            COUNT(*) FILTER (WHERE lifecycle_status = 'ARCHIVED'),
            COUNT(*) FILTER (WHERE lifecycle_status = 'DRAFT')
           FROM marketplace_products WHERE seller_store_id = $1"#,
    )
    .bind(store_id)
    .fetch_one(pool)
    .await?;

    Ok(SellerProductCountsDto {
        active_count: row.0,
        out_of_stock_count: row.1,
        archived_count: row.2,
        draft_count: row.3,
    })
}

pub async fn list_public_products_for_store(
    pool: &PgPool,
    store_id: Uuid,
) -> Result<Vec<MarketplaceProductRow>, SellerStoreError> {
    Ok(sqlx::query_as::<_, MarketplaceProductRow>(
        r#"SELECT p.*, s.store_slug, s.logo_url AS store_logo_url
           FROM marketplace_products p
           JOIN marketplace_seller_stores s ON s.id = p.seller_store_id
           WHERE p.seller_store_id = $1
             AND p.is_active = TRUE
             AND p.lifecycle_status = 'ACTIVE'
             AND p.image_verification_status = 'VERIFIED_COFFEE_BAG'
           ORDER BY p.sold_count DESC, p.updated_at DESC
           LIMIT 80"#,
    )
    .bind(store_id)
    .fetch_all(pool)
    .await?)
}
