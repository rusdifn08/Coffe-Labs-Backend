use serde_json::json;
use uuid::Uuid;

use crate::{
    core::{error::AppResult, AppState},
    modules::admin_control::{
        dto::ControlSnapshotDto,
        error::AdminControlError,
        live_brew_dto::{normalize_live_brew_tier, UpdateLiveBrewConfigDto},
        models::LiveBrewAccessConfigRow,
        repositories::{
            feature_control_repo,
            live_brew_control_repo::{self, UpdateLiveBrewParams},
            pricing_control_repo::{self, NewAuditLogParams},
        },
    },
};

fn row_snapshot_json(r: &LiveBrewAccessConfigRow) -> serde_json::Value {
    json!({
        "is_live_brew_enabled": r.is_live_brew_enabled,
        "broadcast_min_tier": r.broadcast_min_tier,
        "table_qr_studio_min_tier": r.table_qr_studio_min_tier,
        "allow_public_viewer_without_login": r.allow_public_viewer_without_login,
        "allow_world_recipe_live_brew": r.allow_world_recipe_live_brew,
        "max_seats_free": r.max_seats_free,
        "max_seats_pro": r.max_seats_pro,
        "max_seats_business": r.max_seats_business,
        "max_active_sessions_per_user": r.max_active_sessions_per_user,
    })
}

pub async fn update_live_brew_config(
    state: &AppState,
    admin_user_id: Uuid,
    admin_fallback_label: &str,
    req: UpdateLiveBrewConfigDto,
) -> AppResult<ControlSnapshotDto> {
    let broadcast_min_tier = normalize_live_brew_tier(&req.broadcast_min_tier).ok_or_else(|| {
        AdminControlError::InvalidPriceConfig(
            "Tier minimum siaran Live Brew wajib free, pro, business, atau admin.".into(),
        )
    })?;
    let studio_min_tier = normalize_live_brew_tier(&req.table_qr_studio_min_tier).ok_or_else(|| {
        AdminControlError::InvalidPriceConfig(
            "Tier minimum Studio Meja wajib free, pro, business, atau admin.".into(),
        )
    })?;

    let admin_email =
        pricing_control_repo::resolve_admin_email(&state.pool, admin_user_id, admin_fallback_label)
            .await;

    let mut tx = state.pool.begin().await?;
    let existing = live_brew_control_repo::fetch_live_brew_control_tx(&mut tx)
        .await
        .ok();
    let prev_json = existing
        .as_ref()
        .map(row_snapshot_json)
        .unwrap_or_else(|| json!({}));

    let is_enabled = req
        .is_live_brew_enabled
        .unwrap_or_else(|| existing.as_ref().is_none_or(|e| e.is_live_brew_enabled));
    let allow_public = req
        .allow_public_viewer_without_login
        .unwrap_or_else(|| existing.as_ref().is_none_or(|e| e.allow_public_viewer_without_login));
    let allow_world = req
        .allow_world_recipe_live_brew
        .unwrap_or_else(|| existing.as_ref().is_none_or(|e| e.allow_world_recipe_live_brew));

    let max_free = req
        .max_seats_free
        .unwrap_or_else(|| existing.as_ref().map_or(4, |e| e.max_seats_free))
        .clamp(1, 500);
    let max_pro = req
        .max_seats_pro
        .unwrap_or_else(|| existing.as_ref().map_or(15, |e| e.max_seats_pro))
        .clamp(1, 500);
    let max_biz = req
        .max_seats_business
        .unwrap_or_else(|| existing.as_ref().map_or(100, |e| e.max_seats_business))
        .clamp(1, 500);
    let max_sessions = req
        .max_active_sessions_per_user
        .unwrap_or_else(|| existing.as_ref().map_or(3, |e| e.max_active_sessions_per_user))
        .clamp(1, 50);
    let upsell_msg = req
        .custom_upsell_message
        .as_deref()
        .map(str::trim)
        .unwrap_or_else(|| {
            existing
                .as_ref()
                .map_or("", |e| e.custom_upsell_message.as_str())
        });

    let updated = live_brew_control_repo::update_live_brew_control_tx(
        &mut tx,
        UpdateLiveBrewParams {
            is_live_brew_enabled: is_enabled,
            broadcast_min_tier,
            table_qr_studio_min_tier: studio_min_tier,
            allow_public_viewer_without_login: allow_public,
            allow_world_recipe_live_brew: allow_world,
            max_seats_free: max_free,
            max_seats_pro: max_pro,
            max_seats_business: max_biz,
            max_active_sessions_per_user: max_sessions,
            custom_upsell_message: upsell_msg,
            admin_user_id,
        },
    )
    .await?;

    let next_version = feature_control_repo::bump_config_version_tx(&mut tx, admin_user_id).await?;
    pricing_control_repo::insert_audit_log_tx(
        &mut tx,
        NewAuditLogParams {
            admin_user_id,
            admin_email: &admin_email,
            action_category: "LIVE_BREW_CONFIG_UPDATE",
            target_key: "LIVE_BREW_QR",
            previous_state: prev_json,
            new_state: row_snapshot_json(&updated),
            reason_note: req.reason_note.as_deref(),
            config_version_after: next_version,
        },
    )
    .await?;

    tx.commit().await?;
    let snapshot = state.admin_control.reload_from_db(&state.pool).await?;
    state.admin_control.publish_snapshot(snapshot.clone()).await;
    Ok(snapshot)
}
