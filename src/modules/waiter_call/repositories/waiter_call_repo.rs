use sqlx::PgPool;
use uuid::Uuid;

use crate::modules::waiter_call::{error::WaiterCallError, models::TableWaiterCallRow};
pub use crate::modules::waiter_call::repositories::waiter_watchdog_repo::*;

pub const SELECT_CALL_COLS: &str = r#"
    id, store_id, seat_id, seat_label_snapshot, zone_area_snapshot,
    reason_kind::text AS reason_kind, guest_note, guest_session_token,
    status::text AS status, ring_count, quick_reply_message,
    claimed_by_user_id, claimed_by_name, created_at, escalated_at,
    acknowledged_at, resolved_at, ack_latency_ms, total_resolution_ms, updated_at
"#;

pub async fn find_active_call_for_seat(
    pool: &PgPool,
    seat_id: Uuid,
) -> Result<Option<TableWaiterCallRow>, WaiterCallError> {
    let sql = format!(
        "SELECT {SELECT_CALL_COLS} FROM table_waiter_calls
         WHERE seat_id = $1 AND status IN ('RINGING', 'ESCALATED_URGENT', 'ACKNOWLEDGED')
         ORDER BY created_at DESC LIMIT 1"
    );
    Ok(sqlx::query_as::<_, TableWaiterCallRow>(&sql).bind(seat_id).fetch_optional(pool).await?)
}

pub async fn bump_ring_count(
    pool: &PgPool,
    call_id: Uuid,
) -> Result<TableWaiterCallRow, WaiterCallError> {
    let sql = format!(
        "UPDATE table_waiter_calls
         SET ring_count = LEAST(ring_count + 1, 99), updated_at = NOW()
         WHERE id = $1
         RETURNING {SELECT_CALL_COLS}"
    );
    Ok(sqlx::query_as::<_, TableWaiterCallRow>(&sql).bind(call_id).fetch_one(pool).await?)
}

pub async fn insert_call(
    pool: &PgPool,
    call_id: Uuid,
    store_id: Uuid,
    seat_id: Uuid,
    seat_label: &str,
    zone_area: &str,
    reason_kind: &str,
    guest_note: Option<&str>,
    guest_session_token: &str,
    guest_ip_hash: &str,
) -> Result<TableWaiterCallRow, WaiterCallError> {
    let sql = format!(
        "INSERT INTO table_waiter_calls (
            id, store_id, seat_id, seat_label_snapshot, zone_area_snapshot,
            reason_kind, guest_note, guest_session_token, guest_ip_hash, status
        ) VALUES ($1,$2,$3,$4,$5,$6::waiter_call_reason_kind,$7,$8,$9,'RINGING'::waiter_call_status)
        RETURNING {SELECT_CALL_COLS}"
    );
    let row = sqlx::query_as::<_, TableWaiterCallRow>(&sql)
        .bind(call_id)
        .bind(store_id)
        .bind(seat_id)
        .bind(seat_label)
        .bind(zone_area)
        .bind(reason_kind)
        .bind(guest_note)
        .bind(guest_session_token)
        .bind(guest_ip_hash)
        .fetch_one(pool)
        .await?;
    Ok(row)
}

pub async fn atomic_claim_ack(
    pool: &PgPool,
    call_id: Uuid,
    store_id: Uuid,
    user_id: Uuid,
    staff_name: &str,
    quick_reply_message: &str,
) -> Result<Option<TableWaiterCallRow>, WaiterCallError> {
    let sql = format!(
        "UPDATE table_waiter_calls
         SET status = 'ACKNOWLEDGED'::waiter_call_status,
             claimed_by_user_id = $3,
             claimed_by_name = $4,
             quick_reply_message = $5,
             acknowledged_at = NOW(),
             ack_latency_ms = GREATEST(0, (EXTRACT(EPOCH FROM (NOW() - created_at)) * 1000)::INT),
             updated_at = NOW()
         WHERE id = $1 AND store_id = $2
           AND status IN ('RINGING', 'ESCALATED_URGENT')
         RETURNING {SELECT_CALL_COLS}"
    );
    Ok(sqlx::query_as::<_, TableWaiterCallRow>(&sql)
        .bind(call_id)
        .bind(store_id)
        .bind(user_id)
        .bind(staff_name)
        .bind(quick_reply_message)
        .fetch_optional(pool)
        .await?)
}

pub async fn resolve_call(
    pool: &PgPool,
    call_id: Uuid,
    store_id: Uuid,
) -> Result<Option<TableWaiterCallRow>, WaiterCallError> {
    let sql = format!(
        "UPDATE table_waiter_calls
         SET status = 'RESOLVED'::waiter_call_status,
             resolved_at = NOW(),
             total_resolution_ms = GREATEST(0, (EXTRACT(EPOCH FROM (NOW() - created_at)) * 1000)::INT),
             updated_at = NOW()
         WHERE id = $1 AND store_id = $2
           AND status IN ('RINGING', 'ESCALATED_URGENT', 'ACKNOWLEDGED')
         RETURNING {SELECT_CALL_COLS}"
    );
    Ok(sqlx::query_as::<_, TableWaiterCallRow>(&sql)
        .bind(call_id)
        .bind(store_id)
        .fetch_optional(pool)
        .await?)
}

pub async fn cancel_by_guest(
    pool: &PgPool,
    call_id: Uuid,
    guest_session_token: &str,
    guest_ip_hash: &str,
) -> Result<Option<TableWaiterCallRow>, WaiterCallError> {
    let sql = format!(
        "UPDATE table_waiter_calls
         SET status = 'CANCELLED_BY_GUEST'::waiter_call_status, updated_at = NOW()
         WHERE id = $1
           AND status IN ('RINGING', 'ESCALATED_URGENT', 'ACKNOWLEDGED')
           AND (
             (NULLIF($2, '') IS NOT NULL AND guest_session_token = $2)
             OR (NULLIF($3, '') IS NOT NULL AND guest_ip_hash = $3)
           )
         RETURNING {SELECT_CALL_COLS}"
    );
    Ok(sqlx::query_as::<_, TableWaiterCallRow>(&sql)
        .bind(call_id)
        .bind(guest_session_token)
        .bind(guest_ip_hash)
        .fetch_optional(pool)
        .await?)
}

pub async fn get_call_by_id(
    pool: &PgPool,
    call_id: Uuid,
) -> Result<Option<TableWaiterCallRow>, WaiterCallError> {
    let sql = format!("SELECT {SELECT_CALL_COLS} FROM table_waiter_calls WHERE id = $1");
    Ok(sqlx::query_as::<_, TableWaiterCallRow>(&sql).bind(call_id).fetch_optional(pool).await?)
}

pub async fn list_active_calls_for_store(
    pool: &PgPool,
    store_id: Uuid,
) -> Result<Vec<TableWaiterCallRow>, WaiterCallError> {
    let sql = format!(
        "SELECT {SELECT_CALL_COLS} FROM table_waiter_calls
         WHERE store_id = $1 AND status IN ('RINGING', 'ESCALATED_URGENT', 'ACKNOWLEDGED')
         ORDER BY created_at DESC LIMIT 50"
    );
    Ok(sqlx::query_as::<_, TableWaiterCallRow>(&sql).bind(store_id).fetch_all(pool).await?)
}
