use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::modules::seller_store::{
    error::SellerStoreError,
    models::{SellerProductRow, SellerStoreRow},
    product_dto::{SellerVariantInput, UpsertSellerProductRequest},
    repositories::seller_product_repo::SELECT_PRODUCT_COLS,
};
pub use crate::modules::seller_store::repositories::seller_product_status_repo::*;

#[allow(clippy::too_many_arguments)]
pub async fn upsert_product_tx(
    pool: &PgPool,
    store: &SellerStoreRow,
    product_id: Uuid,
    is_update: bool,
    sku_slug: &str,
    req: &UpsertSellerProductRequest,
    computed_price_idr: i64,
    min_price_idr: i64,
    max_price_idr: i64,
    total_stock: i32,
    lifecycle_status: &str,
    discount_pct: i16,
) -> Result<SellerProductRow, SellerStoreError> {
    let mut tx: Transaction<'_, Postgres> = pool.begin().await?;
    let gallery_urls: Vec<String> = req.gallery_assets.iter().map(|g| g.url.clone()).collect();
    let gallery_json = serde_json::json!(gallery_urls);
    let assets_json = serde_json::json!(req.gallery_assets);
    let notes_json = serde_json::json!(req.tasting_notes);
    let is_active = lifecycle_status == "ACTIVE";

    let row = if is_update {
        let sql = format!(
            r#"UPDATE marketplace_products SET
                showcase_id = $3, title = $4, category = $5, origin_region = $6,
                altitude_masl = $7, post_harvest_process = $8, roast_level = $9,
                tasting_notes = $10, description = $11, base_weight_grams = $12,
                price_idr = $13, original_price_idr = $14, discount_pct = $15,
                stock_qty = $16, primary_image_url = $17, primary_cloudinary_public_id = $18,
                primary_image_blurhash = $19, primary_image_size_bytes = $20,
                gallery_image_urls = $21, gallery_assets_json = $22,
                lifecycle_status = $23::seller_product_lifecycle_status,
                has_variants = $24, variant_axes_json = $25, min_price_idr = $26,
                max_price_idr = $27, shipping_weight_grams = $28,
                is_preorder_fresh_roast = $29, preorder_days = $30, seller_sku_code = $31,
                image_verification_status = 'VERIFIED_COFFEE_BAG'::media_verification_status,
                is_active = $32, updated_at = NOW()
            WHERE id = $1 AND seller_store_id = $2
            RETURNING {SELECT_PRODUCT_COLS}"#
        );
        sqlx::query_as::<_, SellerProductRow>(&sql)
            .bind(product_id).bind(store.id).bind(req.showcase_id).bind(req.title.trim())
            .bind(req.category.trim()).bind(req.origin_region.trim()).bind(req.altitude_masl.trim())
            .bind(req.post_harvest_process.trim()).bind(req.roast_level.trim()).bind(&notes_json)
            .bind(req.description.trim()).bind(req.base_weight_grams.max(10))
            .bind(computed_price_idr).bind(req.original_price_idr).bind(discount_pct)
            .bind(total_stock).bind(req.primary_image_url.trim())
            .bind(req.primary_cloudinary_public_id.as_deref()).bind(req.primary_image_blurhash.as_deref())
            .bind(req.primary_image_size_bytes).bind(&gallery_json).bind(&assets_json)
            .bind(lifecycle_status).bind(req.has_variants).bind(&req.variant_axes)
            .bind(min_price_idr).bind(max_price_idr).bind(req.shipping_weight_grams.max(10))
            .bind(req.is_preorder_fresh_roast).bind(req.preorder_days.clamp(0, 14))
            .bind(req.seller_sku_code.as_deref()).bind(is_active)
            .fetch_optional(&mut *tx).await?
            .ok_or(SellerStoreError::ItemNotFound)?
    } else {
        let sql = format!(
            r#"INSERT INTO marketplace_products (
                id, roastery_id, roastery_name, is_mall_roastery, city_origin, sku_slug,
                seller_store_id, showcase_id, title, category, origin_region, altitude_masl,
                post_harvest_process, roast_level, tasting_notes, description, base_weight_grams,
                price_idr, original_price_idr, discount_pct, stock_qty, primary_image_url,
                primary_cloudinary_public_id, primary_image_blurhash, primary_image_size_bytes,
                gallery_image_urls, gallery_assets_json, lifecycle_status, has_variants,
                variant_axes_json, min_price_idr, max_price_idr, shipping_weight_grams,
                is_preorder_fresh_roast, preorder_days, seller_sku_code,
                image_verification_status, is_active
            ) VALUES (
                $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,
                $23,$24,$25,$26,$27,$28::seller_product_lifecycle_status,$29,$30,$31,$32,$33,$34,$35,$36,
                'VERIFIED_COFFEE_BAG'::media_verification_status,$37
            ) RETURNING {SELECT_PRODUCT_COLS}"#
        );
        sqlx::query_as::<_, SellerProductRow>(&sql)
            .bind(product_id).bind(store.linked_roastery_id).bind(&store.store_name)
            .bind(store.is_official_business_mall).bind(&store.city_origin).bind(sku_slug)
            .bind(store.id).bind(req.showcase_id).bind(req.title.trim()).bind(req.category.trim())
            .bind(req.origin_region.trim()).bind(req.altitude_masl.trim())
            .bind(req.post_harvest_process.trim()).bind(req.roast_level.trim()).bind(&notes_json)
            .bind(req.description.trim()).bind(req.base_weight_grams.max(10))
            .bind(computed_price_idr).bind(req.original_price_idr).bind(discount_pct)
            .bind(total_stock).bind(req.primary_image_url.trim())
            .bind(req.primary_cloudinary_public_id.as_deref()).bind(req.primary_image_blurhash.as_deref())
            .bind(req.primary_image_size_bytes).bind(&gallery_json).bind(&assets_json)
            .bind(lifecycle_status).bind(req.has_variants).bind(&req.variant_axes)
            .bind(min_price_idr).bind(max_price_idr).bind(req.shipping_weight_grams.max(10))
            .bind(req.is_preorder_fresh_roast).bind(req.preorder_days.clamp(0, 14))
            .bind(req.seller_sku_code.as_deref()).bind(is_active)
            .fetch_one(&mut *tx).await?
    };

    sync_variants_tx(&mut tx, product_id, req.has_variants, &req.variants, computed_price_idr, total_stock, req.base_weight_grams).await?;
    refresh_store_counts_tx(&mut tx, store.id).await?;
    tx.commit().await?;
    Ok(row)
}

async fn sync_variants_tx(
    tx: &mut Transaction<'_, Postgres>,
    product_id: Uuid,
    has_variants: bool,
    variants: &[SellerVariantInput],
    fallback_price: i64,
    fallback_stock: i32,
    fallback_weight: i32,
) -> Result<(), SellerStoreError> {
    sqlx::query("UPDATE marketplace_product_variants SET is_active = FALSE WHERE product_id = $1")
        .bind(product_id).execute(&mut **tx).await?;
    let rows = if has_variants && !variants.is_empty() {
        variants.to_vec()
    } else {
        vec![SellerVariantInput {
            weight_grams: fallback_weight.max(10),
            grind_option: "Standar".to_string(),
            variant_label: "Standar".to_string(),
            sku_code: None,
            price_idr: fallback_price.max(100),
            original_price_idr: None,
            stock_qty: fallback_stock.max(0),
            shipping_weight_grams: fallback_weight.max(10),
            variant_image_url: None,
        }]
    };
    for v in rows {
        sqlx::query(
            r#"INSERT INTO marketplace_product_variants (
                id, product_id, weight_grams, grind_option, variant_label, sku_code,
                price_idr, original_price_idr, stock_qty, shipping_weight_grams, variant_image_url, is_active
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,TRUE)
            ON CONFLICT (product_id, weight_grams, grind_option) DO UPDATE SET
                variant_label = EXCLUDED.variant_label, sku_code = EXCLUDED.sku_code,
                price_idr = EXCLUDED.price_idr, original_price_idr = EXCLUDED.original_price_idr,
                stock_qty = EXCLUDED.stock_qty, shipping_weight_grams = EXCLUDED.shipping_weight_grams,
                variant_image_url = EXCLUDED.variant_image_url, is_active = TRUE"#,
        )
        .bind(Uuid::now_v7()).bind(product_id).bind(v.weight_grams.max(10))
        .bind(v.grind_option.trim()).bind(v.variant_label.trim()).bind(v.sku_code.as_deref())
        .bind(v.price_idr.max(100)).bind(v.original_price_idr).bind(v.stock_qty.max(0))
        .bind(v.shipping_weight_grams.max(10)).bind(v.variant_image_url.as_deref())
        .execute(&mut **tx).await?;
    }
    Ok(())
}
