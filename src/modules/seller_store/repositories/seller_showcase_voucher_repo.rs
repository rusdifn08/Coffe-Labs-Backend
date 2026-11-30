use chrono::{Duration, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::modules::seller_store::{
    error::SellerStoreError,
    models::{SellerShowcaseRow, SellerVoucherRow},
    store_dto::{CreateShowcaseRequest, CreateVoucherRequest},
};

const VOUCHER_COLS: &str = r#"
    id, store_id, voucher_code, title, discount_kind::text AS discount_kind,
    discount_value, max_discount_cap_idr, min_spend_idr, usage_quota, used_count,
    starts_at, expires_at, is_active, created_at
"#;

pub async fn list_showcases(
    pool: &PgPool,
    store_id: Uuid,
) -> Result<Vec<SellerShowcaseRow>, SellerStoreError> {
    Ok(sqlx::query_as::<_, SellerShowcaseRow>(
        "SELECT * FROM seller_store_showcases
         WHERE store_id = $1 AND is_active = TRUE
         ORDER BY display_order ASC, created_at ASC",
    )
    .bind(store_id)
    .fetch_all(pool)
    .await?)
}

pub async fn create_showcase(
    pool: &PgPool,
    store_id: Uuid,
    req: &CreateShowcaseRequest,
) -> Result<SellerShowcaseRow, SellerStoreError> {
    let row = sqlx::query_as::<_, SellerShowcaseRow>(
        r#"INSERT INTO seller_store_showcases (id, store_id, name, display_order)
           VALUES ($1, $2, $3, $4)
           ON CONFLICT (store_id, name) DO UPDATE SET
               is_active = TRUE,
               display_order = EXCLUDED.display_order
           RETURNING *"#,
    )
    .bind(Uuid::now_v7())
    .bind(store_id)
    .bind(req.name.trim())
    .bind(req.display_order)
    .fetch_one(pool)
    .await?;
    Ok(row)
}

pub async fn delete_showcase(
    pool: &PgPool,
    store_id: Uuid,
    showcase_id: Uuid,
) -> Result<(), SellerStoreError> {
    sqlx::query("DELETE FROM seller_store_showcases WHERE id = $1 AND store_id = $2")
        .bind(showcase_id)
        .bind(store_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list_vouchers(
    pool: &PgPool,
    store_id: Uuid,
    active_only: bool,
) -> Result<Vec<SellerVoucherRow>, SellerStoreError> {
    let sql = if active_only {
        format!(
            "SELECT {VOUCHER_COLS} FROM seller_store_vouchers
             WHERE store_id = $1 AND is_active = TRUE AND expires_at > NOW() AND used_count < usage_quota
             ORDER BY created_at DESC"
        )
    } else {
        format!(
            "SELECT {VOUCHER_COLS} FROM seller_store_vouchers
             WHERE store_id = $1 ORDER BY created_at DESC"
        )
    };
    Ok(sqlx::query_as::<_, SellerVoucherRow>(&sql).bind(store_id).fetch_all(pool).await?)
}

pub async fn create_voucher(
    pool: &PgPool,
    store_id: Uuid,
    req: &CreateVoucherRequest,
) -> Result<SellerVoucherRow, SellerStoreError> {
    let kind = if req.discount_kind.trim().eq_ignore_ascii_case("PERCENTAGE_BPS") {
        "PERCENTAGE_BPS"
    } else {
        "FIXED_IDR"
    };
    let code = req.voucher_code.trim().to_ascii_uppercase();
    let expires_at = Utc::now() + Duration::days(req.valid_days.clamp(1, 365));
    let sql = format!(
        r#"INSERT INTO seller_store_vouchers (
            id, store_id, voucher_code, title, discount_kind, discount_value,
            max_discount_cap_idr, min_spend_idr, usage_quota, expires_at
        ) VALUES ($1,$2,$3,$4,$5::store_voucher_discount_kind,$6,$7,$8,$9,$10)
        RETURNING {VOUCHER_COLS}"#
    );
    let row = sqlx::query_as::<_, SellerVoucherRow>(&sql)
        .bind(Uuid::now_v7())
        .bind(store_id)
        .bind(code)
        .bind(req.title.trim())
        .bind(kind)
        .bind(req.discount_value.max(1))
        .bind(req.max_discount_cap_idr)
        .bind(req.min_spend_idr.max(0))
        .bind(req.usage_quota.max(1))
        .bind(expires_at)
        .fetch_one(pool)
        .await?;
    Ok(row)
}

pub async fn toggle_voucher(
    pool: &PgPool,
    store_id: Uuid,
    voucher_id: Uuid,
) -> Result<SellerVoucherRow, SellerStoreError> {
    let sql = format!(
        "UPDATE seller_store_vouchers SET is_active = NOT is_active
         WHERE id = $1 AND store_id = $2
         RETURNING {VOUCHER_COLS}"
    );
    sqlx::query_as::<_, SellerVoucherRow>(&sql)
        .bind(voucher_id)
        .bind(store_id)
        .fetch_optional(pool)
        .await?
        .ok_or(SellerStoreError::ItemNotFound)
}

pub async fn delete_voucher(
    pool: &PgPool,
    store_id: Uuid,
    voucher_id: Uuid,
) -> Result<(), SellerStoreError> {
    sqlx::query("DELETE FROM seller_store_vouchers WHERE id = $1 AND store_id = $2")
        .bind(voucher_id)
        .bind(store_id)
        .execute(pool)
        .await?;
    Ok(())
}
