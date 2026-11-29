use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::modules::live_brew::{
    error::LiveBrewError,
    table_order_dto::{
        OrderItemStationKind, TableLiveOrderDto, TableOrderItemDto, TableOrderItemStatus,
        TableOrderOverallStatus,
    },
};

pub use crate::modules::live_brew::repositories::table_order_mutations_repo::{
    find_or_create_active_order, insert_order_item, update_item_status_and_eta,
};
pub use crate::modules::live_brew::repositories::table_order_queries_repo::{
    fetch_seat_aggregates_for_store, list_active_orders_for_store,
};
pub use crate::modules::live_brew::repositories::table_order_session_link_repo::{
    clear_seat_active_orders, link_item_to_live_session, mark_linked_items_ready_by_session,
};

#[derive(Debug, Clone, FromRow)]
pub struct TableLiveOrderRow {
    pub id: Uuid,
    pub store_id: Uuid,
    pub seat_id: Uuid,
    pub seat_label: Option<String>,
    pub zone_area: Option<String>,
    pub order_number: String,
    pub customer_name: String,
    pub customer_notes: Option<String>,
    pub overall_status: String,
    pub aggregate_version: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct TableOrderItemRow {
    pub id: Uuid,
    pub order_id: Uuid,
    pub seat_id: Uuid,
    pub station_kind: String,
    pub item_name: String,
    pub quantity: i16,
    pub variant_notes: Option<String>,
    pub status: String,
    pub estimated_minutes: i16,
    pub status_started_at: DateTime<Utc>,
    pub eta_target_at: Option<DateTime<Utc>>,
    pub ready_at: Option<DateTime<Utc>>,
    pub served_at: Option<DateTime<Utc>>,
    pub linked_live_brew_session_id: Option<Uuid>,
}

#[derive(Debug, Clone, FromRow)]
struct ItemStoreRow {
    #[sqlx(flatten)]
    item: TableOrderItemRow,
    store_id: Uuid,
    order_number: String,
    customer_name: String,
}

pub fn row_to_item_dto(r: &TableOrderItemRow) -> TableOrderItemDto {
    let status = TableOrderItemStatus::from_str_lossy(&r.status);
    TableOrderItemDto {
        id: r.id,
        order_id: r.order_id,
        seat_id: r.seat_id,
        station_kind: OrderItemStationKind::from_str_lossy(&r.station_kind),
        item_name: r.item_name.clone(),
        quantity: r.quantity,
        variant_notes: r.variant_notes.clone(),
        status,
        status_label_id: status.label_id().to_string(),
        estimated_minutes: r.estimated_minutes,
        status_started_server_ms: r.status_started_at.timestamp_millis(),
        eta_target_server_ms: r.eta_target_at.map(|d| d.timestamp_millis()),
        ready_server_ms: r.ready_at.map(|d| d.timestamp_millis()),
        served_server_ms: r.served_at.map(|d| d.timestamp_millis()),
        linked_live_brew_session_id: r.linked_live_brew_session_id,
    }
}

pub fn row_to_order_dto(r: &TableLiveOrderRow, items: Vec<TableOrderItemDto>) -> TableLiveOrderDto {
    TableLiveOrderDto {
        id: r.id,
        store_id: r.store_id,
        seat_id: r.seat_id,
        seat_label: r.seat_label.clone(),
        zone_area: r.zone_area.clone(),
        order_number: r.order_number.clone(),
        customer_name: r.customer_name.clone(),
        customer_notes: r.customer_notes.clone(),
        overall_status: TableOrderOverallStatus::from_str_lossy(&r.overall_status),
        aggregate_version: r.aggregate_version,
        items,
        created_server_ms: r.created_at.timestamp_millis(),
        updated_server_ms: r.updated_at.timestamp_millis(),
    }
}

pub async fn fetch_active_order_for_seat(
    pool: &PgPool,
    seat_id: Uuid,
) -> Result<Option<TableLiveOrderDto>, LiveBrewError> {
    let order = sqlx::query_as::<_, TableLiveOrderRow>(
        r#"SELECT o.id, o.store_id, o.seat_id, s.seat_label, s.zone_area, o.order_number,
                  o.customer_name, o.customer_notes, o.overall_status::text AS overall_status,
                  o.aggregate_version, o.created_at, o.updated_at
           FROM table_live_orders o
           LEFT JOIN business_cafe_seats s ON s.id = o.seat_id
           WHERE o.seat_id = $1 AND o.overall_status <> 'CLOSED_CLEARED'
           ORDER BY o.created_at DESC
           LIMIT 1"#,
    )
    .bind(seat_id)
    .fetch_optional(pool)
    .await?;

    let Some(ord) = order else {
        return Ok(None);
    };

    let items = sqlx::query_as::<_, TableOrderItemRow>(
        r#"SELECT id, order_id, seat_id, station_kind::text AS station_kind, item_name,
                  quantity, variant_notes, status::text AS status, estimated_minutes,
                  status_started_at, eta_target_at, ready_at, served_at, linked_live_brew_session_id
           FROM table_order_items
           WHERE order_id = $1 AND status <> 'CANCELLED'
           ORDER BY created_at ASC"#,
    )
    .bind(ord.id)
    .fetch_all(pool)
    .await?;

    Ok(Some(row_to_order_dto(
        &ord,
        items.iter().map(row_to_item_dto).collect(),
    )))
}

pub async fn fetch_order_item_with_store(
    pool: &PgPool,
    item_id: Uuid,
) -> Result<Option<(TableOrderItemRow, Uuid, String, String)>, LiveBrewError> {
    let row = sqlx::query_as::<_, ItemStoreRow>(
        r#"SELECT i.id, i.order_id, i.seat_id, i.station_kind::text AS station_kind,
                  i.item_name, i.quantity, i.variant_notes, i.status::text AS status,
                  i.estimated_minutes, i.status_started_at, i.eta_target_at,
                  i.ready_at, i.served_at, i.linked_live_brew_session_id,
                  o.store_id, o.order_number, o.customer_name
           FROM table_order_items i
           JOIN table_live_orders o ON o.id = i.order_id
           WHERE i.id = $1"#,
    )
    .bind(item_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| (r.item, r.store_id, r.order_number, r.customer_name)))
}
