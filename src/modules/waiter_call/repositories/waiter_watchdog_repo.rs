use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::modules::waiter_call::{
    error::WaiterCallError,
    models::{TableWaiterCallRow, WaiterAnalyticsRow},
    repositories::waiter_call_repo::SELECT_CALL_COLS,
};

pub async fn fetch_last_resolved_at_for_seat(
    pool: &PgPool,
    seat_id: Uuid,
) -> Result<Option<DateTime<Utc>>, WaiterCallError> {
    let row = sqlx::query_scalar::<_, Option<DateTime<Utc>>>(
        "SELECT resolved_at FROM table_waiter_calls
         WHERE seat_id = $1 AND status = 'RESOLVED' AND resolved_at IS NOT NULL
         ORDER BY resolved_at DESC LIMIT 1",
    )
    .bind(seat_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.flatten())
}

pub async fn escalate_due_calls(pool: &PgPool) -> Result<Vec<TableWaiterCallRow>, WaiterCallError> {
    let sql = format!(
        "UPDATE table_waiter_calls c
         SET status = 'ESCALATED_URGENT'::waiter_call_status, escalated_at = NOW(), updated_at = NOW()
         WHERE c.status = 'RINGING'
           AND EXISTS (
               SELECT 1 FROM business_waiter_call_settings s
               WHERE s.store_id = c.store_id
                 AND c.created_at <= NOW() - (s.escalation_timeout_sec * INTERVAL '1 second')
           )
         RETURNING {SELECT_CALL_COLS}"
    );
    Ok(sqlx::query_as::<_, TableWaiterCallRow>(&sql).fetch_all(pool).await?)
}

pub async fn expire_stale_calls(pool: &PgPool) -> Result<Vec<TableWaiterCallRow>, WaiterCallError> {
    let sql = format!(
        "UPDATE table_waiter_calls
         SET status = 'EXPIRED'::waiter_call_status, updated_at = NOW()
         WHERE status IN ('RINGING', 'ESCALATED_URGENT')
           AND created_at <= NOW() - INTERVAL '30 minutes'
         RETURNING {SELECT_CALL_COLS}"
    );
    Ok(sqlx::query_as::<_, TableWaiterCallRow>(&sql).fetch_all(pool).await?)
}

pub async fn fetch_today_analytics(
    pool: &PgPool,
    store_id: Uuid,
) -> Result<WaiterAnalyticsRow, WaiterCallError> {
    let row = sqlx::query_as::<_, WaiterAnalyticsRow>(
        r#"SELECT
            COUNT(*) FILTER (WHERE created_at >= CURRENT_DATE) AS total_calls_today,
            COUNT(*) FILTER (WHERE status IN ('RINGING','ESCALATED_URGENT','ACKNOWLEDGED')) AS active_calls_now,
            COUNT(*) FILTER (WHERE created_at >= CURRENT_DATE AND escalated_at IS NOT NULL) AS escalated_calls_today,
            COUNT(*) FILTER (WHERE created_at >= CURRENT_DATE AND status = 'RESOLVED') AS resolved_calls_today,
            AVG(ack_latency_ms) FILTER (WHERE created_at >= CURRENT_DATE AND ack_latency_ms IS NOT NULL)::float8 AS avg_ack_latency_ms,
            AVG(total_resolution_ms) FILTER (WHERE created_at >= CURRENT_DATE AND total_resolution_ms IS NOT NULL)::float8 AS avg_resolution_ms,
            MIN(ack_latency_ms) FILTER (WHERE created_at >= CURRENT_DATE AND ack_latency_ms IS NOT NULL) AS fastest_ack_ms
        FROM table_waiter_calls WHERE store_id = $1"#,
    )
    .bind(store_id)
    .fetch_one(pool)
    .await?;
    Ok(row)
}
