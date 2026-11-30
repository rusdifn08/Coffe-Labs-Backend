use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::{
    core::error::AppResult,
    modules::admin_control::models::LiveBrewAccessConfigRow,
};

const LB_COLS: &str = r#"
    is_live_brew_enabled, broadcast_min_tier, table_qr_studio_min_tier,
    allow_public_viewer_without_login, allow_world_recipe_live_brew,
    max_seats_free, max_seats_pro, max_seats_business,
    max_active_sessions_per_user, custom_upsell_message
"#;

pub async fn fetch_live_brew_control(pool: &PgPool) -> AppResult<LiveBrewAccessConfigRow> {
    let sql = format!("SELECT {LB_COLS} FROM live_brew_access_config WHERE config_id = 1");
    Ok(sqlx::query_as::<_, LiveBrewAccessConfigRow>(&sql)
        .fetch_one(pool)
        .await?)
}

pub async fn fetch_live_brew_control_tx(
    tx: &mut Transaction<'_, Postgres>,
) -> AppResult<LiveBrewAccessConfigRow> {
    let sql = format!(
        "SELECT {LB_COLS} FROM live_brew_access_config WHERE config_id = 1 FOR UPDATE"
    );
    Ok(sqlx::query_as::<_, LiveBrewAccessConfigRow>(&sql)
        .fetch_one(&mut **tx)
        .await?)
}

pub struct UpdateLiveBrewParams<'a> {
    pub is_live_brew_enabled: bool,
    pub broadcast_min_tier: &'a str,
    pub table_qr_studio_min_tier: &'a str,
    pub allow_public_viewer_without_login: bool,
    pub allow_world_recipe_live_brew: bool,
    pub max_seats_free: i32,
    pub max_seats_pro: i32,
    pub max_seats_business: i32,
    pub max_active_sessions_per_user: i32,
    pub custom_upsell_message: &'a str,
    pub admin_user_id: Uuid,
}

pub async fn update_live_brew_control_tx(
    tx: &mut Transaction<'_, Postgres>,
    p: UpdateLiveBrewParams<'_>,
) -> AppResult<LiveBrewAccessConfigRow> {
    let sql = format!(
        "INSERT INTO live_brew_access_config (
            config_id, is_live_brew_enabled, broadcast_min_tier, table_qr_studio_min_tier,
            allow_public_viewer_without_login, allow_world_recipe_live_brew,
            max_seats_free, max_seats_pro, max_seats_business,
            max_active_sessions_per_user, custom_upsell_message, updated_by_admin_id, updated_at
         ) VALUES (1, $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, NOW())
         ON CONFLICT (config_id) DO UPDATE SET
            is_live_brew_enabled = EXCLUDED.is_live_brew_enabled,
            broadcast_min_tier = EXCLUDED.broadcast_min_tier,
            table_qr_studio_min_tier = EXCLUDED.table_qr_studio_min_tier,
            allow_public_viewer_without_login = EXCLUDED.allow_public_viewer_without_login,
            allow_world_recipe_live_brew = EXCLUDED.allow_world_recipe_live_brew,
            max_seats_free = EXCLUDED.max_seats_free,
            max_seats_pro = EXCLUDED.max_seats_pro,
            max_seats_business = EXCLUDED.max_seats_business,
            max_active_sessions_per_user = EXCLUDED.max_active_sessions_per_user,
            custom_upsell_message = EXCLUDED.custom_upsell_message,
            updated_by_admin_id = EXCLUDED.updated_by_admin_id,
            updated_at = NOW()
         RETURNING {LB_COLS}"
    );
    Ok(sqlx::query_as::<_, LiveBrewAccessConfigRow>(&sql)
        .bind(p.is_live_brew_enabled)
        .bind(p.broadcast_min_tier)
        .bind(p.table_qr_studio_min_tier)
        .bind(p.allow_public_viewer_without_login)
        .bind(p.allow_world_recipe_live_brew)
        .bind(p.max_seats_free)
        .bind(p.max_seats_pro)
        .bind(p.max_seats_business)
        .bind(p.max_active_sessions_per_user)
        .bind(p.custom_upsell_message)
        .bind(p.admin_user_id)
        .fetch_one(&mut **tx)
        .await?)
}
