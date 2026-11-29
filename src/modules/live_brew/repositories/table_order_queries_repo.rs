use std::collections::HashMap;

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::modules::live_brew::{
    error::LiveBrewError,
    repositories::table_order_repo::{
        row_to_item_dto, row_to_order_dto, TableLiveOrderRow, TableOrderItemRow,
    },
    table_order_dto::{TableLiveOrderDto, TableOrderItemDto},
};

#[derive(Debug, Clone, FromRow)]
struct SeatAggRow {
    seat_id: Uuid,
    active_items_count: i64,
    processing_count: i64,
    min_eta: Option<DateTime<Utc>>,
}

pub async fn list_active_orders_for_store(
    pool: &PgPool,
    store_id: Uuid,
) -> Result<Vec<TableLiveOrderDto>, LiveBrewError> {
    let orders = sqlx::query_as::<_, TableLiveOrderRow>(
        r#"SELECT o.id, o.store_id, o.seat_id, s.seat_label, s.zone_area, o.order_number,
                  o.customer_name, o.customer_notes, o.overall_status::text AS overall_status,
                  o.aggregate_version, o.created_at, o.updated_at
           FROM table_live_orders o
           LEFT JOIN business_cafe_seats s ON s.id = o.seat_id
           WHERE o.store_id = $1 AND o.overall_status <> 'CLOSED_CLEARED'
           ORDER BY o.updated_at DESC
           LIMIT 60"#,
    )
    .bind(store_id)
    .fetch_all(pool)
    .await?;

    if orders.is_empty() {
        return Ok(Vec::new());
    }

    let order_ids: Vec<Uuid> = orders.iter().map(|o| o.id).collect();
    let items = sqlx::query_as::<_, TableOrderItemRow>(
        r#"SELECT id, order_id, seat_id, station_kind::text AS station_kind, item_name,
                  quantity, variant_notes, status::text AS status, estimated_minutes,
                  status_started_at, eta_target_at, ready_at, served_at, linked_live_brew_session_id
           FROM table_order_items
           WHERE order_id = ANY($1) AND status <> 'CANCELLED'
           ORDER BY created_at ASC"#,
    )
    .bind(&order_ids)
    .fetch_all(pool)
    .await?;

    let mut by_order: HashMap<Uuid, Vec<TableOrderItemDto>> = HashMap::new();
    for item in &items {
        by_order.entry(item.order_id).or_default().push(row_to_item_dto(item));
    }

    Ok(orders
        .iter()
        .map(|o| {
            let its = by_order.remove(&o.id).unwrap_or_default();
            row_to_order_dto(o, its)
        })
        .collect())
}

pub async fn fetch_seat_aggregates_for_store(
    pool: &PgPool,
    store_id: Uuid,
) -> Result<HashMap<Uuid, (i64, i64, Option<i64>)>, LiveBrewError> {
    let rows = sqlx::query_as::<_, SeatAggRow>(
        r#"SELECT o.seat_id,
                  COUNT(i.id) AS active_items_count,
                  COUNT(i.id) FILTER (WHERE i.status IN ('QUEUED','COOKING','PREPARING','BREWING_LIVE','PLATING')) AS processing_count,
                  MIN(i.eta_target_at) FILTER (WHERE i.status IN ('COOKING','PREPARING','PLATING')) AS min_eta
           FROM table_live_orders o
           JOIN table_order_items i ON i.order_id = o.id
           WHERE o.store_id = $1 AND o.overall_status <> 'CLOSED_CLEARED' AND i.status <> 'CANCELLED'
           GROUP BY o.seat_id"#,
    )
    .bind(store_id)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| {
            (
                r.seat_id,
                (r.active_items_count, r.processing_count, r.min_eta.map(|d| d.timestamp_millis())),
            )
        })
        .collect())
}
