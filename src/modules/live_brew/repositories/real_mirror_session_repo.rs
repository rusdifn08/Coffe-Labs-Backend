use sqlx::PgPool;
use uuid::Uuid;

use crate::modules::live_brew::{
    address_cipher::encode_dynamic_session_code,
    error::LiveBrewError,
    mirror_dto::CreateRealMirrorSessionRequest,
    mirror_models::LiveBrewRealSessionRow,
    repositories::real_mirror_session_queries::REAL_SESSION_COLS,
};

pub use crate::modules::live_brew::repositories::real_mirror_session_queries::{
    archive_session, fetch_by_id, fetch_by_share_code, increment_cheers, persist_snapshot_state,
};

pub async fn create_real_session(
    pool: &PgPool,
    brewer_user_id: Uuid,
    brewer_display_name: &str,
    req: &CreateRealMirrorSessionRequest,
    secret: &str,
    is_business: bool,
    store_id: Option<Uuid>,
) -> Result<LiveBrewRealSessionRow, LiveBrewError> {
    let id = Uuid::now_v7();
    let seq_seed: u64 = (chrono::Utc::now().timestamp_micros().unsigned_abs() % 90_000_000_000) + 1;
    let share_code = encode_dynamic_session_code(seq_seed, secret);
    let is_running_init = req.initial_timer_running.unwrap_or(false);
    let init_elapsed_ms = req.initial_elapsed_ms.unwrap_or(0).max(0);
    let init_step_idx = req.initial_step_index.unwrap_or(0).max(0);
    let init_temp_c = req.initial_temp_c.unwrap_or(92.0).clamp(0.0, 105.0);
    let init_weight_g = req.initial_weight_g.unwrap_or(0.0).max(0.0);
    let init_timer_status = if is_running_init {
        "RUNNING"
    } else if init_elapsed_ms > 0 {
        "PAUSED"
    } else {
        "IDLE"
    };
    let init_anchor_ms: Option<i64> = if is_running_init {
        Some(chrono::Utc::now().timestamp_millis())
    } else {
        None
    };

    let initial_phase = if is_running_init {
        "BREWING_ACTIVE"
    } else if init_elapsed_ms > 0 {
        "BREWING_PAUSED"
    } else if req.selected_recipe_title.is_some() && req.bean_snapshot_json.is_some() {
        "PRE_BREW_CALIBRATED"
    } else if req.selected_recipe_title.is_some() {
        "BREWER_SELECTING_BEAN"
    } else {
        "BREWER_SELECTING_RECIPE"
    };

    let q = format!(
        r#"INSERT INTO live_brew_real_sessions (
                id, share_code, is_business_session, store_id, seat_id,
                pos_order_id, pos_order_number, pos_order_status,
                brewer_user_id, brewer_display_name, customer_name,
                phase, state_version, selected_method_id, selected_method_name,
                selected_recipe_id, selected_recipe_title, recipe_snapshot_json,
                selected_bean_id, bean_snapshot_json,
                timer_status, timer_accumulated_ms, timer_anchor_server_ms,
                current_step_index, current_weight_g, current_temp_c,
                started_at
            ) VALUES (
                $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,
                $12::live_brew_mirror_phase, 1, $13,$14,$15,$16,$17,$18,$19,
                $20::live_timer_status, $21, $22, $23, $24, $25,
                CASE WHEN $20 = 'RUNNING' THEN NOW() ELSE NULL END
            )
            RETURNING {}"#,
        REAL_SESSION_COLS
    );

    let row = sqlx::query_as::<_, LiveBrewRealSessionRow>(&q)
        .bind(id)
        .bind(&share_code)
        .bind(is_business)
        .bind(store_id)
        .bind(req.seat_id)
        .bind(req.pos_order_id)
        .bind(&req.pos_order_number)
        .bind(req.pos_order_number.as_ref().map(|_| "BREWING"))
        .bind(brewer_user_id)
        .bind(brewer_display_name)
        .bind(req.customer_name.as_deref().unwrap_or("Tamu Coffee Labs"))
        .bind(initial_phase)
        .bind(&req.selected_method_id)
        .bind(&req.selected_method_name)
        .bind(req.selected_recipe_id)
        .bind(&req.selected_recipe_title)
        .bind(req.recipe_snapshot_json.clone().unwrap_or_else(|| serde_json::json!({})))
        .bind(req.selected_bean_id)
        .bind(req.bean_snapshot_json.clone().unwrap_or_else(|| serde_json::json!({})))
        .bind(init_timer_status)
        .bind(init_elapsed_ms)
        .bind(init_anchor_ms)
        .bind(init_step_idx)
        .bind(init_weight_g)
        .bind(init_temp_c)
        .fetch_one(pool)
        .await?;

    if let Some(seat_id) = req.seat_id {
        let _ = sqlx::query(
            r#"UPDATE business_cafe_seats
               SET active_live_session_id = $2,
                   active_pos_order_status = COALESCE($3, active_pos_order_status),
                   updated_at = NOW()
               WHERE id = $1"#,
        )
        .bind(seat_id)
        .bind(row.id)
        .bind(req.pos_order_number.as_ref().map(|_| "BREWING"))
        .execute(pool)
        .await;
    }

    Ok(row)
}

pub use crate::modules::live_brew::repositories::seat_repo::{
    count_pos_queue_ahead, update_seat_pos_binding,
};
