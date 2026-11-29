use sqlx::PgPool;
use uuid::Uuid;

use crate::modules::live_brew::error::LiveBrewError;

pub async fn link_item_to_live_session(
    pool: &PgPool,
    item_id: Uuid,
    order_id: Uuid,
    session_id: Uuid,
) -> Result<(), LiveBrewError> {
    sqlx::query(
        r#"UPDATE table_order_items
           SET status = 'BREWING_LIVE'::table_order_item_status,
               linked_live_brew_session_id = $2, status_started_at = NOW(), updated_at = NOW()
           WHERE id = $1"#,
    )
    .bind(item_id)
    .bind(session_id)
    .execute(pool)
    .await?;

    let _ = sqlx::query(
        "UPDATE table_live_orders SET aggregate_version = aggregate_version + 1, updated_at = NOW() WHERE id = $1",
    )
    .bind(order_id)
    .execute(pool)
    .await;
    Ok(())
}

pub async fn mark_linked_items_ready_by_session(
    pool: &PgPool,
    session_id: Uuid,
) -> Result<Option<(Uuid, Uuid)>, LiveBrewError> {
    let row = sqlx::query_as::<_, (Uuid, Uuid)>(
        r#"UPDATE table_order_items
           SET status = 'READY_TO_SERVE'::table_order_item_status,
               ready_at = COALESCE(ready_at, NOW()),
               eta_target_at = NULL,
               updated_at = NOW()
           WHERE linked_live_brew_session_id = $1
             AND status NOT IN ('SERVED', 'CANCELLED')
           RETURNING order_id, seat_id"#,
    )
    .bind(session_id)
    .fetch_optional(pool)
    .await?;

    if let Some((order_id, _)) = row {
        let _ = sqlx::query(
            "UPDATE table_live_orders SET aggregate_version = aggregate_version + 1, updated_at = NOW() WHERE id = $1",
        )
        .bind(order_id)
        .execute(pool)
        .await;
    }
    Ok(row)
}

pub async fn clear_seat_active_orders(
    pool: &PgPool,
    store_id: Uuid,
    seat_id: Uuid,
) -> Result<Vec<Uuid>, LiveBrewError> {
    sqlx::query(
        r#"UPDATE table_live_orders
           SET overall_status = 'CLOSED_CLEARED'::table_order_overall_status,
               aggregate_version = aggregate_version + 1,
               closed_at = NOW(), updated_at = NOW()
           WHERE seat_id = $1 AND store_id = $2 AND overall_status <> 'CLOSED_CLEARED'"#,
    )
    .bind(seat_id)
    .bind(store_id)
    .execute(pool)
    .await?;

    let archived_sids = sqlx::query_scalar::<_, Uuid>(
        r#"UPDATE live_brew_real_sessions
           SET phase = 'ARCHIVED'::live_brew_mirror_phase,
               timer_status = 'FINISHED'::live_timer_status,
               timer_anchor_server_ms = NULL,
               completed_at = COALESCE(completed_at, NOW()), updated_at = NOW()
           WHERE seat_id = $1 AND phase <> 'ARCHIVED'
           RETURNING id"#,
    )
    .bind(seat_id)
    .fetch_all(pool)
    .await?;

    let _ = sqlx::query(
        r#"UPDATE business_cafe_seats
           SET active_live_session_id = NULL, active_pos_order_id = NULL,
               active_pos_order_number = NULL, active_pos_order_status = NULL,
               active_pos_items_summary = NULL, active_pos_customer_name = NULL, updated_at = NOW()
           WHERE id = $1 AND store_id = $2"#,
    )
    .bind(seat_id)
    .bind(store_id)
    .execute(pool)
    .await;

    Ok(archived_sids)
}
