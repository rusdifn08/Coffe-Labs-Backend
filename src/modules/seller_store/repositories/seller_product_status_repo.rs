use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::modules::seller_store::{
    error::SellerStoreError,
    models::SellerProductRow,
    product_dto::QuickPriceStockRequest,
    repositories::seller_product_repo::SELECT_PRODUCT_COLS,
};

pub async fn quick_update_stock_price_tx(
    pool: &PgPool,
    store_id: Uuid,
    product_id: Uuid,
    req: &QuickPriceStockRequest,
) -> Result<SellerProductRow, SellerStoreError> {
    let mut tx = pool.begin().await?;
    for v in &req.variants {
        sqlx::query(
            "UPDATE marketplace_product_variants SET price_idr = $3, stock_qty = $4
             WHERE id = $1 AND product_id = $2",
        )
        .bind(v.variant_id)
        .bind(product_id)
        .bind(v.price_idr.max(100))
        .bind(v.stock_qty.max(0))
        .execute(&mut *tx)
        .await?;
    }
    let next_status = if req.stock_qty <= 0 { "OUT_OF_STOCK" } else { "ACTIVE" };
    let sql = format!(
        r#"UPDATE marketplace_products SET
            price_idr = $3, original_price_idr = COALESCE($4, original_price_idr),
            min_price_idr = $3, max_price_idr = GREATEST(COALESCE(max_price_idr, $3), $3),
            stock_qty = $5,
            lifecycle_status = CASE WHEN lifecycle_status IN ('DRAFT','ARCHIVED') THEN lifecycle_status
                                    ELSE $6::seller_product_lifecycle_status END,
            is_active = CASE WHEN lifecycle_status IN ('DRAFT','ARCHIVED') THEN is_active
                             ELSE ($5 > 0) END,
            updated_at = NOW()
           WHERE id = $1 AND seller_store_id = $2
           RETURNING {SELECT_PRODUCT_COLS}"#
    );
    let row = sqlx::query_as::<_, SellerProductRow>(&sql)
        .bind(product_id)
        .bind(store_id)
        .bind(req.price_idr.max(100))
        .bind(req.original_price_idr)
        .bind(req.stock_qty.max(0))
        .bind(next_status)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(SellerStoreError::ItemNotFound)?;
    refresh_store_counts_tx(&mut tx, store_id).await?;
    tx.commit().await?;
    Ok(row)
}

pub async fn update_lifecycle_status(
    pool: &PgPool,
    store_id: Uuid,
    product_id: Uuid,
    status: &str,
) -> Result<SellerProductRow, SellerStoreError> {
    let is_active = status == "ACTIVE";
    let sql = format!(
        r#"UPDATE marketplace_products
           SET lifecycle_status = $3::seller_product_lifecycle_status,
               is_active = $4, updated_at = NOW()
           WHERE id = $1 AND seller_store_id = $2
           RETURNING {SELECT_PRODUCT_COLS}"#
    );
    let row = sqlx::query_as::<_, SellerProductRow>(&sql)
        .bind(product_id)
        .bind(store_id)
        .bind(status)
        .bind(is_active)
        .fetch_optional(pool)
        .await?
        .ok_or(SellerStoreError::ItemNotFound)?;
    sqlx::query(
        "UPDATE marketplace_seller_stores SET active_products_count = (
            SELECT COUNT(*)::int FROM marketplace_products WHERE seller_store_id = $1 AND lifecycle_status = 'ACTIVE'
         ) WHERE id = $1",
    )
    .bind(store_id)
    .execute(pool)
    .await?;
    Ok(row)
}

pub async fn delete_product(pool: &PgPool, store_id: Uuid, product_id: Uuid) -> Result<(), SellerStoreError> {
    sqlx::query("DELETE FROM marketplace_products WHERE id = $1 AND seller_store_id = $2")
        .bind(product_id)
        .bind(store_id)
        .execute(pool)
        .await?;
    sqlx::query(
        "UPDATE marketplace_seller_stores SET active_products_count = (
            SELECT COUNT(*)::int FROM marketplace_products WHERE seller_store_id = $1 AND lifecycle_status = 'ACTIVE'
         ) WHERE id = $1",
    )
    .bind(store_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn refresh_store_counts_tx(tx: &mut Transaction<'_, Postgres>, store_id: Uuid) -> Result<(), SellerStoreError> {
    sqlx::query(
        "UPDATE marketplace_seller_stores SET active_products_count = (
            SELECT COUNT(*)::int FROM marketplace_products WHERE seller_store_id = $1 AND lifecycle_status = 'ACTIVE'
         ), updated_at = NOW() WHERE id = $1",
    )
    .bind(store_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
