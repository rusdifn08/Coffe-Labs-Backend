use std::collections::HashMap;

use rand::Rng;
use uuid::Uuid;

use crate::core::AppState;
use crate::modules::seller_store::{
    error::SellerStoreError,
    models::{SellerStoreRow, SellerVariantRow},
    product_dto::{
        SellerProductWithVariantsDto, SellerVariantInput, UpsertSellerProductRequest,
    },
    repositories::{seller_product_mutations_repo, seller_product_repo},
    services::cloudinary_gc_service::{
        invalidate_marketplace_caches, validate_image_size_budget,
    },
};
pub use crate::modules::seller_store::services::seller_product_ops_service::*;

pub fn compute_pricing_and_lifecycle(
    has_variants: bool,
    base_price_idr: i64,
    base_stock: i32,
    original_price_idr: Option<i64>,
    variants: &[SellerVariantInput],
    publish_immediately: bool,
) -> (i64, i64, i64, i32, &'static str, i16) {
    let (eff_price, min_p, max_p, total_stock) = if has_variants && !variants.is_empty() {
        let min_v = variants.iter().map(|v| v.price_idr.max(100)).min().unwrap_or(base_price_idr.max(100));
        let max_v = variants.iter().map(|v| v.price_idr.max(100)).max().unwrap_or(min_v);
        let sum_stock: i32 = variants.iter().map(|v| v.stock_qty.max(0)).sum();
        (min_v, min_v, max_v, sum_stock)
    } else {
        let p = base_price_idr.max(100);
        (p, p, p, base_stock.max(0))
    };

    let status = if !publish_immediately {
        "DRAFT"
    } else if total_stock <= 0 {
        "OUT_OF_STOCK"
    } else {
        "ACTIVE"
    };

    let discount_pct = match original_price_idr {
        Some(orig) if orig > eff_price => {
            (((orig - eff_price) * 100) / orig).clamp(1, 95) as i16
        }
        _ => 0,
    };

    (eff_price, min_p, max_p, total_stock, status, discount_pct)
}

fn generate_sku_slug(store_slug: &str, title: &str) -> String {
    let base: String = title
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let trimmed = base.trim_matches('-');
    let mut rng = rand::thread_rng();
    let suffix: u32 = rng.gen_range(10000..99999);
    format!("{store_slug}-{}-{suffix}", trimmed.chars().take(60).collect::<String>())
}

pub async fn list_products_with_variants(
    state: &AppState,
    store_id: Uuid,
    status: Option<&str>,
    search: Option<&str>,
) -> Result<Vec<SellerProductWithVariantsDto>, SellerStoreError> {
    let rows = seller_product_repo::list_seller_products(&state.pool, store_id, status, search).await?;
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let variants = seller_product_repo::list_variants_for_products(&state.pool, &ids).await?;
    let mut vmap: HashMap<Uuid, Vec<SellerVariantRow>> = HashMap::new();
    for v in variants {
        vmap.entry(v.product_id).or_default().push(v);
    }
    Ok(rows
        .into_iter()
        .map(|product| {
            let pid = product.id;
            SellerProductWithVariantsDto {
                product,
                variants: vmap.remove(&pid).unwrap_or_default(),
            }
        })
        .collect())
}

pub async fn upsert_product(
    state: &AppState,
    store: &SellerStoreRow,
    existing_id: Option<Uuid>,
    req: UpsertSellerProductRequest,
) -> Result<SellerProductWithVariantsDto, SellerStoreError> {
    if req.title.trim().len() < 2 {
        return Err(SellerStoreError::BadRequest("Nama produk minimal 2 karakter.".to_string()));
    }
    if req.primary_image_url.trim().is_empty() {
        return Err(SellerStoreError::BadRequest("Minimal 1 foto produk terkompresi wajib diunggah.".to_string()));
    }
    validate_image_size_budget(req.primary_image_size_bytes)?;
    for asset in &req.gallery_assets {
        validate_image_size_budget(asset.size_bytes)?;
    }

    let (eff_price, min_p, max_p, total_stock, status, discount_pct) = compute_pricing_and_lifecycle(
        req.has_variants,
        req.price_idr,
        req.stock_qty,
        req.original_price_idr,
        &req.variants,
        req.publish_immediately,
    );

    let product_id = existing_id.unwrap_or_else(Uuid::now_v7);
    let slug = generate_sku_slug(&store.store_slug, &req.title);
    let row = seller_product_mutations_repo::upsert_product_tx(
        &state.pool, store, product_id, existing_id.is_some(), &slug, &req,
        eff_price, min_p, max_p, total_stock, status, discount_pct,
    ).await?;

    invalidate_marketplace_caches(state, &store.store_slug).await;
    let variants = seller_product_repo::list_variants_for_products(&state.pool, &[row.id]).await?;
    Ok(SellerProductWithVariantsDto { product: row, variants })
}
