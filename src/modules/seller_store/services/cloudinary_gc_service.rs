use fred::interfaces::KeysInterface;
use uuid::Uuid;

use crate::core::{storage::CloudinaryUploadSignature, AppState};
use crate::modules::seller_store::error::SellerStoreError;

pub const MAX_SELLER_IMAGE_BYTES: i32 = 160_000;

pub fn validate_image_size_budget(size_bytes: i32) -> Result<(), SellerStoreError> {
    if size_bytes < 0 || size_bytes > MAX_SELLER_IMAGE_BYTES {
        return Err(SellerStoreError::ImageExceedsSizeBudget {
            size_bytes,
            max_bytes: MAX_SELLER_IMAGE_BYTES,
        });
    }
    Ok(())
}

pub fn sign_seller_upload(
    state: &AppState,
    store_id: Uuid,
    asset_kind: &str,
    size_bytes: i32,
) -> Result<CloudinaryUploadSignature, SellerStoreError> {
    validate_image_size_budget(size_bytes)?;
    let folder_suffix = match asset_kind.trim().to_ascii_lowercase().as_str() {
        "logo" => "logo",
        "banner" => "banner",
        _ => "products",
    };
    let folder = format!("coffeelabs/stores/{store_id}/{folder_suffix}");
    state
        .cloudinary
        .generate_upload_signature(&folder, None)
        .map_err(|e| SellerStoreError::Internal(e.to_string()))
}

pub fn enqueue_cloudinary_gc(state: &AppState, public_ids: Vec<String>) {
    let cleaned: Vec<String> = public_ids
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if cleaned.is_empty() {
        return;
    }
    state.rabbitmq.publish_json(
        "",
        "seller.cloudinary.gc",
        &serde_json::json!({
            "event": "DELETE_CLOUDINARY_ASSETS",
            "public_ids": cleaned,
        }),
    );
}

pub async fn invalidate_marketplace_caches(state: &AppState, store_slug: &str) {
    state.caches.directory_l1.invalidate("marketplace:flash_sale:verified").await;
    state.caches.directory_l1.invalidate(&format!("store:profile:{store_slug}")).await;
    if let Some(rp) = state.redis.active_pool() {
        let keys = vec![
            "mkt:catalog:all".to_string(),
            format!("store:profile:{store_slug}"),
        ];
        let _ = tokio::time::timeout(
            std::time::Duration::from_millis(80),
            rp.next().del::<i64, _>(keys),
        )
        .await;
    }
}
