use sqlx::PgPool;
use uuid::Uuid;

use crate::modules::seller_store::{
    error::SellerStoreError,
    models::{PublicSellerStoreRow, RoasteryImportHint, SellerStoreRow},
    store_dto::{CreateSellerStoreRequest, UpdateSellerStoreSettingsRequest},
};

pub async fn find_store_by_owner(
    pool: &PgPool,
    owner_user_id: Uuid,
) -> Result<Option<SellerStoreRow>, SellerStoreError> {
    Ok(sqlx::query_as::<_, SellerStoreRow>(
        "SELECT * FROM marketplace_seller_stores WHERE owner_user_id = $1 LIMIT 1",
    )
    .bind(owner_user_id)
    .fetch_optional(pool)
    .await?)
}

pub async fn find_public_store_by_slug(
    pool: &PgPool,
    slug: &str,
) -> Result<Option<PublicSellerStoreRow>, SellerStoreError> {
    Ok(sqlx::query_as::<_, PublicSellerStoreRow>(
        r#"SELECT id, store_slug, store_name, store_description, logo_url, logo_blurhash,
                  banner_url, banner_blurhash, city_origin, is_vacation_mode,
                  vacation_notice_text, operating_hours_summary, enabled_couriers_json,
                  allow_self_pickup, chat_auto_reply_enabled, chat_auto_reply_message,
                  is_official_business_mall, active_products_count, total_orders_completed,
                  followers_count, avg_rating, chat_response_rate_pct
           FROM marketplace_seller_stores
           WHERE LOWER(store_slug) = LOWER($1) AND is_active = TRUE
           LIMIT 1"#,
    )
    .bind(slug.trim())
    .fetch_optional(pool)
    .await?)
}

pub async fn list_public_stores(
    pool: &PgPool,
) -> Result<Vec<PublicSellerStoreRow>, SellerStoreError> {
    Ok(sqlx::query_as::<_, PublicSellerStoreRow>(
        r#"SELECT id, store_slug, store_name, store_description, logo_url, logo_blurhash,
                  banner_url, banner_blurhash, city_origin, is_vacation_mode,
                  vacation_notice_text, operating_hours_summary, enabled_couriers_json,
                  allow_self_pickup, chat_auto_reply_enabled, chat_auto_reply_message,
                  is_official_business_mall, active_products_count, total_orders_completed,
                  followers_count, avg_rating, chat_response_rate_pct
           FROM marketplace_seller_stores
           WHERE is_active = TRUE
           ORDER BY active_products_count DESC, avg_rating DESC, created_at DESC
           LIMIT 50"#,
    )
    .fetch_all(pool)
    .await?)
}

pub async fn fetch_roastery_hint_for_owner(
    pool: &PgPool,
    owner_user_id: Uuid,
) -> Result<Option<RoasteryImportHint>, SellerStoreError> {
    Ok(sqlx::query_as::<_, RoasteryImportHint>(
        r#"SELECT id, name, city, address, description, logo_url, banner_url
           FROM coffee_roasteries
           WHERE owner_user_id = $1
           LIMIT 1"#,
    )
    .bind(owner_user_id)
    .fetch_optional(pool)
    .await?)
}

pub async fn create_store(
    pool: &PgPool,
    store_id: Uuid,
    owner_user_id: Uuid,
    slug: &str,
    req: &CreateSellerStoreRequest,
) -> Result<SellerStoreRow, SellerStoreError> {
    let couriers = if req.enabled_couriers.is_empty() {
        serde_json::json!(["JNE", "JNT", "SICEPAT", "SELF_PICKUP"])
    } else {
        serde_json::json!(req.enabled_couriers)
    };
    let row = sqlx::query_as::<_, SellerStoreRow>(
        r#"INSERT INTO marketplace_seller_stores (
            id, owner_user_id, linked_roastery_id, store_slug, store_name,
            store_description, logo_url, logo_cloudinary_public_id, logo_blurhash,
            logo_size_bytes, banner_url, banner_cloudinary_public_id, banner_blurhash,
            banner_size_bytes, city_origin, province, pickup_address,
            enabled_couriers_json, allow_self_pickup
        ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19)
        RETURNING *"#,
    )
    .bind(store_id)
    .bind(owner_user_id)
    .bind(req.linked_roastery_id)
    .bind(slug)
    .bind(req.store_name.trim())
    .bind(req.store_description.trim())
    .bind(req.logo_url.trim())
    .bind(req.logo_cloudinary_public_id.as_deref())
    .bind(req.logo_blurhash.as_deref())
    .bind(req.logo_size_bytes)
    .bind(req.banner_url.as_deref())
    .bind(req.banner_cloudinary_public_id.as_deref())
    .bind(req.banner_blurhash.as_deref())
    .bind(req.banner_size_bytes)
    .bind(req.city_origin.trim())
    .bind(req.province.trim())
    .bind(req.pickup_address.trim())
    .bind(couriers)
    .bind(req.allow_self_pickup.unwrap_or(true))
    .fetch_one(pool)
    .await?;
    Ok(row)
}

pub async fn update_store_settings(
    pool: &PgPool,
    store_id: Uuid,
    req: &UpdateSellerStoreSettingsRequest,
) -> Result<SellerStoreRow, SellerStoreError> {
    let couriers = serde_json::json!(req.enabled_couriers);
    let quick_replies = serde_json::json!(req.chat_quick_replies);
    let row = sqlx::query_as::<_, SellerStoreRow>(
        r#"UPDATE marketplace_seller_stores SET
            store_name = $2,
            store_description = $3,
            logo_url = COALESCE($4, logo_url),
            logo_cloudinary_public_id = COALESCE($5, logo_cloudinary_public_id),
            logo_blurhash = COALESCE($6, logo_blurhash),
            logo_size_bytes = COALESCE($7, logo_size_bytes),
            banner_url = COALESCE($8, banner_url),
            banner_cloudinary_public_id = COALESCE($9, banner_cloudinary_public_id),
            banner_blurhash = COALESCE($10, banner_blurhash),
            banner_size_bytes = COALESCE($11, banner_size_bytes),
            city_origin = $12,
            province = $13,
            pickup_address = $14,
            whatsapp_cs = $15,
            is_vacation_mode = $16,
            vacation_notice_text = $17,
            operating_hours_summary = $18,
            enabled_couriers_json = $19,
            allow_self_pickup = $20,
            default_preorder_days = $21,
            chat_auto_reply_enabled = $22,
            chat_auto_reply_message = $23,
            chat_quick_replies_json = $24,
            payout_bank_name = $25,
            payout_account_number = $26,
            payout_account_holder = $27,
            updated_at = NOW()
        WHERE id = $1
        RETURNING *"#,
    )
    .bind(store_id)
    .bind(req.store_name.trim())
    .bind(req.store_description.trim())
    .bind(req.logo_url.as_deref())
    .bind(req.logo_cloudinary_public_id.as_deref())
    .bind(req.logo_blurhash.as_deref())
    .bind(req.logo_size_bytes)
    .bind(req.banner_url.as_deref())
    .bind(req.banner_cloudinary_public_id.as_deref())
    .bind(req.banner_blurhash.as_deref())
    .bind(req.banner_size_bytes)
    .bind(req.city_origin.trim())
    .bind(req.province.trim())
    .bind(req.pickup_address.trim())
    .bind(req.whatsapp_cs.as_deref())
    .bind(req.is_vacation_mode)
    .bind(req.vacation_notice_text.trim())
    .bind(req.operating_hours_summary.trim())
    .bind(couriers)
    .bind(req.allow_self_pickup)
    .bind(req.default_preorder_days.clamp(0, 14))
    .bind(req.chat_auto_reply_enabled)
    .bind(req.chat_auto_reply_message.trim())
    .bind(quick_replies)
    .bind(req.payout_bank_name.as_deref())
    .bind(req.payout_account_number.as_deref())
    .bind(req.payout_account_holder.as_deref())
    .fetch_one(pool)
    .await?;
    Ok(row)
}
