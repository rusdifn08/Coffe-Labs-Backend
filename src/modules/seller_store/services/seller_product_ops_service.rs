use uuid::Uuid;

use crate::core::AppState;
use crate::modules::seller_store::{
    error::SellerStoreError,
    models::{SellerProductRow, SellerStoreRow},
    product_dto::{
        QuickPriceStockRequest, SellerProductWithVariantsDto, SellerVariantInput,
        UpsertSellerProductRequest,
    },
    repositories::{seller_product_mutations_repo, seller_product_repo},
    services::{
        cloudinary_gc_service::{enqueue_cloudinary_gc, invalidate_marketplace_caches},
        seller_product_service::upsert_product,
    },
};

pub async fn quick_price_stock(
    state: &AppState,
    store: &SellerStoreRow,
    product_id: Uuid,
    req: QuickPriceStockRequest,
) -> Result<SellerProductWithVariantsDto, SellerStoreError> {
    let row = seller_product_mutations_repo::quick_update_stock_price_tx(
        &state.pool, store.id, product_id, &req,
    ).await?;
    invalidate_marketplace_caches(state, &store.store_slug).await;
    let variants = seller_product_repo::list_variants_for_products(&state.pool, &[row.id]).await?;
    Ok(SellerProductWithVariantsDto { product: row, variants })
}

pub async fn change_status(
    state: &AppState,
    store: &SellerStoreRow,
    product_id: Uuid,
    raw_status: &str,
) -> Result<SellerProductRow, SellerStoreError> {
    let status = match raw_status.trim().to_ascii_uppercase().as_str() {
        "ACTIVE" => "ACTIVE",
        "OUT_OF_STOCK" => "OUT_OF_STOCK",
        "ARCHIVED" => "ARCHIVED",
        _ => "DRAFT",
    };
    let row = seller_product_mutations_repo::update_lifecycle_status(
        &state.pool, store.id, product_id, status,
    ).await?;
    invalidate_marketplace_caches(state, &store.store_slug).await;
    Ok(row)
}

pub async fn duplicate_product(
    state: &AppState,
    store: &SellerStoreRow,
    product_id: Uuid,
) -> Result<SellerProductWithVariantsDto, SellerStoreError> {
    let orig = seller_product_repo::find_seller_product(&state.pool, store.id, product_id)
        .await?.ok_or(SellerStoreError::ItemNotFound)?;
    let variants = seller_product_repo::list_variants_for_products(&state.pool, &[orig.id]).await?;
    let v_inputs: Vec<SellerVariantInput> = variants.into_iter().map(|v| SellerVariantInput {
        weight_grams: v.weight_grams,
        grind_option: v.grind_option,
        variant_label: v.variant_label,
        sku_code: v.sku_code,
        price_idr: v.price_idr,
        original_price_idr: v.original_price_idr,
        stock_qty: v.stock_qty,
        shipping_weight_grams: v.shipping_weight_grams,
        variant_image_url: v.variant_image_url,
    }).collect();
    let copy_req = UpsertSellerProductRequest {
        title: format!("{} (Salinan)", orig.title),
        category: orig.category,
        showcase_id: orig.showcase_id,
        origin_region: orig.origin_region,
        altitude_masl: orig.altitude_masl,
        post_harvest_process: orig.post_harvest_process,
        roast_level: orig.roast_level,
        tasting_notes: serde_json::from_value(orig.tasting_notes).unwrap_or_default(),
        description: orig.description,
        base_weight_grams: orig.base_weight_grams,
        price_idr: orig.price_idr,
        original_price_idr: orig.original_price_idr,
        stock_qty: orig.stock_qty,
        primary_image_url: orig.primary_image_url,
        primary_cloudinary_public_id: orig.primary_cloudinary_public_id,
        primary_image_blurhash: orig.primary_image_blurhash,
        primary_image_size_bytes: orig.primary_image_size_bytes.min(160_000),
        gallery_assets: serde_json::from_value(orig.gallery_assets_json).unwrap_or_default(),
        publish_immediately: false,
        has_variants: orig.has_variants,
        variant_axes: orig.variant_axes_json,
        variants: v_inputs,
        shipping_weight_grams: orig.shipping_weight_grams,
        is_preorder_fresh_roast: orig.is_preorder_fresh_roast,
        preorder_days: orig.preorder_days,
        seller_sku_code: orig.seller_sku_code,
    };
    upsert_product(state, store, None, copy_req).await
}

pub async fn delete_product(
    state: &AppState,
    store: &SellerStoreRow,
    product_id: Uuid,
) -> Result<(), SellerStoreError> {
    if let Some(existing) = seller_product_repo::find_seller_product(&state.pool, store.id, product_id).await? {
        if let Some(pid) = existing.primary_cloudinary_public_id {
            enqueue_cloudinary_gc(state, vec![pid]);
        }
    }
    seller_product_mutations_repo::delete_product(&state.pool, store.id, product_id).await?;
    invalidate_marketplace_caches(state, &store.store_slug).await;
    Ok(())
}
