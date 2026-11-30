use sqlx::PgPool;
use uuid::Uuid;

use crate::modules::seller_store::{
    error::SellerStoreError,
    models::SellerOrderRow,
    store_dto::{SellerOrderCountersDto, ShipOrderRequest},
};

const SELECT_ORDER_COLS: &str = r#"
    id, order_number, store_id, buyer_user_id, buyer_name,
    shipping_address_text, courier_code, tracking_resi_number,
    items_snapshot_json, subtotal_idr, voucher_discount_idr,
    shipping_fee_idr, grand_total_idr,
    fulfillment_status::text AS fulfillment_status,
    seller_notes, shipped_at, completed_at, created_at, updated_at
"#;

pub async fn get_order_metrics_summary(
    pool: &PgPool,
    store_id: Uuid,
) -> Result<SellerOrderCountersDto, SellerStoreError> {
    let row = sqlx::query_as::<_, (i64, i64, i64, i64, i64)>(
        r#"SELECT
            COUNT(*) FILTER (WHERE fulfillment_status = 'TO_SHIP'),
            COUNT(*) FILTER (WHERE fulfillment_status = 'SHIPPING'),
            COUNT(*) FILTER (WHERE fulfillment_status = 'COMPLETED'),
            COUNT(*) FILTER (WHERE fulfillment_status = 'CANCELLED'),
            COALESCE(SUM(grand_total_idr) FILTER (
                WHERE fulfillment_status IN ('TO_SHIP','SHIPPING','COMPLETED')
                  AND created_at >= date_trunc('month', NOW())
            ), 0)::bigint
           FROM seller_marketplace_orders WHERE store_id = $1"#,
    )
    .bind(store_id)
    .fetch_one(pool)
    .await?;

    Ok(SellerOrderCountersDto {
        to_ship_count: row.0,
        shipping_count: row.1,
        completed_count: row.2,
        cancelled_count: row.3,
        monthly_revenue_idr: row.4,
    })
}

pub async fn list_store_orders(
    pool: &PgPool,
    store_id: Uuid,
    status_filter: Option<&str>,
) -> Result<Vec<SellerOrderRow>, SellerStoreError> {
    let status = status_filter
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("ALL"))
        .map(str::to_ascii_uppercase);
    let sql = format!(
        "SELECT {SELECT_ORDER_COLS} FROM seller_marketplace_orders
         WHERE store_id = $1
           AND ($2::text IS NULL OR fulfillment_status::text = $2)
         ORDER BY created_at DESC LIMIT 80"
    );
    Ok(sqlx::query_as::<_, SellerOrderRow>(&sql)
        .bind(store_id)
        .bind(status)
        .fetch_all(pool)
        .await?)
}

pub async fn ship_order_with_resi(
    pool: &PgPool,
    store_id: Uuid,
    order_id: Uuid,
    req: &ShipOrderRequest,
) -> Result<SellerOrderRow, SellerStoreError> {
    let sql = format!(
        r#"UPDATE seller_marketplace_orders SET
            fulfillment_status = 'SHIPPING'::seller_order_fulfillment_status,
            tracking_resi_number = $3,
            courier_code = COALESCE($4, courier_code),
            seller_notes = COALESCE($5, seller_notes),
            shipped_at = NOW(),
            updated_at = NOW()
           WHERE id = $1 AND store_id = $2
           RETURNING {SELECT_ORDER_COLS}"#
    );
    sqlx::query_as::<_, SellerOrderRow>(&sql)
        .bind(order_id)
        .bind(store_id)
        .bind(req.tracking_resi_number.trim())
        .bind(req.courier_code.as_deref())
        .bind(req.seller_notes.as_deref())
        .fetch_optional(pool)
        .await?
        .ok_or(SellerStoreError::ItemNotFound)
}

pub async fn cancel_order(
    pool: &PgPool,
    store_id: Uuid,
    order_id: Uuid,
) -> Result<SellerOrderRow, SellerStoreError> {
    let sql = format!(
        r#"UPDATE seller_marketplace_orders SET
            fulfillment_status = 'CANCELLED'::seller_order_fulfillment_status,
            updated_at = NOW()
           WHERE id = $1 AND store_id = $2
           RETURNING {SELECT_ORDER_COLS}"#
    );
    sqlx::query_as::<_, SellerOrderRow>(&sql)
        .bind(order_id)
        .bind(store_id)
        .fetch_optional(pool)
        .await?
        .ok_or(SellerStoreError::ItemNotFound)
}
