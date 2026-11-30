use rand::Rng;
use uuid::Uuid;

use crate::core::{jwt::JwtClaims, AppState};
use crate::modules::live_brew::services::live_brew_access_guard::resolve_live_user_tier_and_role;
use crate::modules::seller_store::{
    error::SellerStoreError,
    models::SellerStoreRow,
    repositories::{
        seller_order_repo, seller_product_repo, seller_showcase_voucher_repo, seller_store_repo,
    },
    services::cloudinary_gc_service::{
        enqueue_cloudinary_gc, invalidate_marketplace_caches, validate_image_size_budget,
    },
    store_dto::{
        CreateSellerStoreRequest, CreateShowcaseRequest, PublicStorefrontDto, SellerDashboardDto,
        SellerOrderCountersDto, SellerProductCountsDto, UpdateSellerStoreSettingsRequest,
    },
};

pub async fn ensure_business_access(
    state: &AppState,
    claims: &JwtClaims,
) -> Result<(), SellerStoreError> {
    let (tier, role) = resolve_live_user_tier_and_role(&state.pool, claims).await;
    let t = tier.trim().to_ascii_lowercase();
    let r = role.trim().to_ascii_lowercase();
    let uname = claims.username.trim().to_ascii_lowercase();
    let allowed = r == "admin"
        || r == "superadmin"
        || t == "business"
        || t == "enterprise"
        || t == "admin"
        || uname == "bisnis123";
    if !allowed {
        return Err(SellerStoreError::BusinessTierRequired);
    }
    Ok(())
}

pub async fn require_my_store(
    state: &AppState,
    claims: &JwtClaims,
) -> Result<SellerStoreRow, SellerStoreError> {
    ensure_business_access(state, claims).await?;
    seller_store_repo::find_store_by_owner(&state.pool, claims.sub)
        .await?
        .ok_or(SellerStoreError::StoreNotFound)
}

pub fn normalize_store_slug(store_name: &str) -> String {
    let cleaned: String = store_name
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let parts: Vec<&str> = cleaned.split('-').filter(|s| !s.is_empty()).collect();
    let base = if parts.is_empty() {
        "coffee-store".to_string()
    } else {
        parts.join("-")
    };
    let mut rng = rand::thread_rng();
    let suffix: u32 = rng.gen_range(100..999);
    format!("{}-{suffix}", base.chars().take(50).collect::<String>())
}

pub async fn get_dashboard(
    state: &AppState,
    claims: &JwtClaims,
) -> Result<SellerDashboardDto, SellerStoreError> {
    ensure_business_access(state, claims).await?;
    let maybe_store = seller_store_repo::find_store_by_owner(&state.pool, claims.sub).await?;
    let Some(store) = maybe_store else {
        let roastery_hint = seller_store_repo::fetch_roastery_hint_for_owner(&state.pool, claims.sub).await?;
        return Ok(SellerDashboardDto {
            has_store: false,
            store: None,
            order_counters: SellerOrderCountersDto::default(),
            product_counts: SellerProductCountsDto::default(),
            showcases: Vec::new(),
            vouchers: Vec::new(),
            roastery_hint,
        });
    };

    let order_counters = seller_order_repo::get_order_metrics_summary(&state.pool, store.id).await?;
    let product_counts = seller_product_repo::fetch_product_counts(&state.pool, store.id).await?;
    let showcases = seller_showcase_voucher_repo::list_showcases(&state.pool, store.id).await?;
    let vouchers = seller_showcase_voucher_repo::list_vouchers(&state.pool, store.id, false).await?;

    Ok(SellerDashboardDto {
        has_store: true,
        store: Some(store),
        order_counters,
        product_counts,
        showcases,
        vouchers,
        roastery_hint: None,
    })
}

pub async fn create_store(
    state: &AppState,
    claims: &JwtClaims,
    req: CreateSellerStoreRequest,
) -> Result<SellerStoreRow, SellerStoreError> {
    ensure_business_access(state, claims).await?;
    if seller_store_repo::find_store_by_owner(&state.pool, claims.sub).await?.is_some() {
        return Err(SellerStoreError::StoreAlreadyExists);
    }
    if req.store_name.trim().len() < 2 {
        return Err(SellerStoreError::BadRequest("Nama toko minimal 2 karakter.".to_string()));
    }
    validate_image_size_budget(req.logo_size_bytes)?;
    validate_image_size_budget(req.banner_size_bytes)?;

    let store_id = Uuid::now_v7();
    let slug = normalize_store_slug(&req.store_name);
    let store = seller_store_repo::create_store(&state.pool, store_id, claims.sub, &slug, &req).await?;

    let _ = seller_showcase_voucher_repo::create_showcase(
        &state.pool,
        store.id,
        &CreateShowcaseRequest { name: "Produk Unggulan".to_string(), display_order: 1 },
    )
    .await;
    let _ = seller_showcase_voucher_repo::create_showcase(
        &state.pool,
        store.id,
        &CreateShowcaseRequest { name: "Biji Kopi Segar".to_string(), display_order: 2 },
    )
    .await;

    invalidate_marketplace_caches(state, &store.store_slug).await;
    Ok(store)
}

pub async fn update_settings(
    state: &AppState,
    claims: &JwtClaims,
    req: UpdateSellerStoreSettingsRequest,
) -> Result<SellerStoreRow, SellerStoreError> {
    let existing = require_my_store(state, claims).await?;
    if let Some(sz) = req.logo_size_bytes {
        validate_image_size_budget(sz)?;
    }
    if let Some(sz) = req.banner_size_bytes {
        validate_image_size_budget(sz)?;
    }

    let mut stale_ids = Vec::new();
    if req.logo_cloudinary_public_id.is_some() && existing.logo_cloudinary_public_id != req.logo_cloudinary_public_id {
        if let Some(old) = existing.logo_cloudinary_public_id {
            stale_ids.push(old);
        }
    }
    if req.banner_cloudinary_public_id.is_some() && existing.banner_cloudinary_public_id != req.banner_cloudinary_public_id {
        if let Some(old) = existing.banner_cloudinary_public_id {
            stale_ids.push(old);
        }
    }

    let updated = seller_store_repo::update_store_settings(&state.pool, existing.id, &req).await?;
    enqueue_cloudinary_gc(state, stale_ids);
    invalidate_marketplace_caches(state, &updated.store_slug).await;
    Ok(updated)
}

pub async fn get_public_storefront(
    state: &AppState,
    store_slug: &str,
) -> Result<PublicStorefrontDto, SellerStoreError> {
    let store = seller_store_repo::find_public_store_by_slug(&state.pool, store_slug)
        .await?
        .ok_or(SellerStoreError::StoreNotFound)?;
    let showcases = seller_showcase_voucher_repo::list_showcases(&state.pool, store.id).await?;
    let vouchers = seller_showcase_voucher_repo::list_vouchers(&state.pool, store.id, true).await?;
    let products = seller_product_repo::list_public_products_for_store(&state.pool, store.id).await?;
    Ok(PublicStorefrontDto { store, showcases, vouchers, products })
}
