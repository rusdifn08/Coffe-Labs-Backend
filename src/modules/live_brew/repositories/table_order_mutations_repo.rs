use chrono::{DateTime, Duration, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::modules::live_brew::{
    error::LiveBrewError,
    repositories::table_order_repo::{TableLiveOrderRow, TableOrderItemRow},
    table_order_dto::{AddTableOrderItemInput, TableOrderItemStatus},
};

pub async fn find_or_create_active_order(
    pool: &PgPool,
    store_id: Uuid,
    seat_id: Uuid,
    created_by: Uuid,
    customer_name: Option<&str>,
    customer_notes: Option<&str>,
) -> Result<TableLiveOrderRow, LiveBrewError> {
    if let Some(existing) = sqlx::query_as::<_, TableLiveOrderRow>(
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
    .await?
    {
        return Ok(existing);
    }

    let order_id = Uuid::now_v7();
    let seq = (Utc::now().timestamp_millis().unsigned_abs() % 900) + 100;
    let order_number = format!("ORD-{seq:03}");
    let cname = customer_name.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("Tamu");

    let row = sqlx::query_as::<_, TableLiveOrderRow>(
        r#"INSERT INTO table_live_orders (
                id, store_id, seat_id, order_number, customer_name, customer_notes,
                overall_status, aggregate_version, created_by_user_id
           ) VALUES ($1, $2, $3, $4, $5, $6, 'ACTIVE'::table_order_overall_status, 1, $7)
           RETURNING id, store_id, seat_id, NULL::text AS seat_label, NULL::text AS zone_area,
                     order_number, customer_name, customer_notes,
                     overall_status::text AS overall_status, aggregate_version, created_at, updated_at"#,
    )
    .bind(order_id)
    .bind(store_id)
    .bind(seat_id)
    .bind(&order_number)
    .bind(cname)
    .bind(customer_notes)
    .bind(created_by)
    .fetch_one(pool)
    .await?;

    let _ = sqlx::query(
        r#"UPDATE business_cafe_seats
           SET active_pos_order_id = $2, active_pos_order_number = $3,
               active_pos_customer_name = $4, active_pos_order_status = 'QUEUED', updated_at = NOW()
           WHERE id = $1"#,
    )
    .bind(seat_id)
    .bind(row.id)
    .bind(&row.order_number)
    .bind(&row.customer_name)
    .execute(pool)
    .await;

    Ok(row)
}

pub async fn insert_order_item(
    pool: &PgPool,
    order_id: Uuid,
    seat_id: Uuid,
    input: &AddTableOrderItemInput,
) -> Result<TableOrderItemRow, LiveBrewError> {
    let status = input.initial_status.unwrap_or(TableOrderItemStatus::Queued);
    let est_mins = input.estimated_minutes.unwrap_or(5).clamp(0, 180);
    let eta_at: Option<DateTime<Utc>> = match status {
        TableOrderItemStatus::Cooking | TableOrderItemStatus::Preparing | TableOrderItemStatus::Plating => {
            Some(Utc::now() + Duration::minutes(est_mins as i64))
        }
        _ => None,
    };

    let item = sqlx::query_as::<_, TableOrderItemRow>(
        r#"INSERT INTO table_order_items (
                id, order_id, seat_id, station_kind, item_name, quantity, variant_notes,
                status, estimated_minutes, status_started_at, eta_target_at
           ) VALUES (
                $1, $2, $3, $4::order_item_station_kind, $5, $6, $7,
                $8::table_order_item_status, $9, NOW(), $10
           )
           RETURNING id, order_id, seat_id, station_kind::text AS station_kind, item_name,
                     quantity, variant_notes, status::text AS status, estimated_minutes,
                     status_started_at, eta_target_at, ready_at, served_at, linked_live_brew_session_id"#,
    )
    .bind(Uuid::now_v7())
    .bind(order_id)
    .bind(seat_id)
    .bind(input.station_kind.as_db_str())
    .bind(input.item_name.trim())
    .bind(input.quantity.unwrap_or(1).clamp(1, 50))
    .bind(&input.variant_notes)
    .bind(status.as_db_str())
    .bind(est_mins)
    .bind(eta_at)
    .fetch_one(pool)
    .await?;

    let _ = sqlx::query(
        r#"UPDATE table_live_orders
           SET overall_status = 'ACTIVE'::table_order_overall_status,
               aggregate_version = aggregate_version + 1, updated_at = NOW()
           WHERE id = $1"#,
    )
    .bind(order_id)
    .execute(pool)
    .await;

    Ok(item)
}

pub async fn update_item_status_and_eta(
    pool: &PgPool,
    existing: &TableOrderItemRow,
    status_opt: Option<TableOrderItemStatus>,
    est_mins_opt: Option<i16>,
    delta_mins_opt: Option<i16>,
) -> Result<TableOrderItemRow, LiveBrewError> {
    let cur_status = TableOrderItemStatus::from_str_lossy(&existing.status);
    let next_status = status_opt.unwrap_or(cur_status);
    let now = Utc::now();

    let next_mins = if let Some(d) = delta_mins_opt {
        (existing.estimated_minutes + d).clamp(0, 180)
    } else if let Some(m) = est_mins_opt {
        m.clamp(0, 180)
    } else {
        existing.estimated_minutes
    };

    let next_eta: Option<DateTime<Utc>> = match next_status {
        TableOrderItemStatus::ReadyToServe | TableOrderItemStatus::Served | TableOrderItemStatus::Cancelled | TableOrderItemStatus::Queued => None,
        _ if delta_mins_opt.is_some() => {
            let shifted = existing.eta_target_at.unwrap_or(now) + Duration::minutes(delta_mins_opt.unwrap_or(0) as i64);
            Some(if shifted < now { now } else { shifted })
        }
        _ if status_opt.is_some() || est_mins_opt.is_some() || existing.eta_target_at.is_none() => {
            Some(now + Duration::minutes(next_mins as i64))
        }
        _ => existing.eta_target_at,
    };

    let updated = sqlx::query_as::<_, TableOrderItemRow>(
        r#"UPDATE table_order_items
           SET status = $2::table_order_item_status,
               estimated_minutes = $3,
               status_started_at = CASE WHEN $4 THEN NOW() ELSE status_started_at END,
               eta_target_at = $5,
               ready_at = CASE WHEN $2 IN ('READY_TO_SERVE', 'SERVED') THEN COALESCE(ready_at, NOW()) ELSE ready_at END,
               served_at = CASE WHEN $2 = 'SERVED' THEN COALESCE(served_at, NOW()) ELSE served_at END,
               updated_at = NOW()
           WHERE id = $1
           RETURNING id, order_id, seat_id, station_kind::text AS station_kind, item_name,
                     quantity, variant_notes, status::text AS status, estimated_minutes,
                     status_started_at, eta_target_at, ready_at, served_at, linked_live_brew_session_id"#,
    )
    .bind(existing.id)
    .bind(next_status.as_db_str())
    .bind(next_mins)
    .bind(status_opt.is_some() && next_status != cur_status)
    .bind(next_eta)
    .fetch_one(pool)
    .await?;

    let _ = sqlx::query(
        r#"UPDATE table_live_orders
           SET aggregate_version = aggregate_version + 1,
               overall_status = CASE WHEN NOT EXISTS (
                   SELECT 1 FROM table_order_items WHERE order_id = $1 AND status NOT IN ('SERVED', 'CANCELLED')
               ) THEN 'ALL_SERVED'::table_order_overall_status ELSE 'ACTIVE'::table_order_overall_status END,
               updated_at = NOW()
           WHERE id = $1"#,
    )
    .bind(existing.order_id)
    .execute(pool)
    .await;

    Ok(updated)
}
