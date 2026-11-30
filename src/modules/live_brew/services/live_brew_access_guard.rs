use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    core::{
        error::{AppError, AppResult},
        jwt::JwtClaims,
        AppState,
    },
    modules::{
        admin_control::live_brew_dto::required_tier_display,
        live_brew::repositories::branding_seat_repo,
    },
};

pub async fn resolve_live_user_tier_and_role(pool: &PgPool, claims: &JwtClaims) -> (String, String) {
    if let Ok(Some((live_tier, live_role))) =
        sqlx::query_as::<_, (String, String)>("SELECT tier, role FROM users WHERE id = $1")
            .bind(claims.sub)
            .fetch_optional(pool)
            .await
    {
        return (live_tier, live_role);
    }
    (claims.tier.clone(), claims.role.clone())
}

fn format_gate_error(custom_msg: &str, min_tier: &str, context_label: &str) -> AppError {
    let trimmed = custom_msg.trim();
    if !trimmed.is_empty() {
        return AppError::Forbidden(trimmed.to_string());
    }
    let tier_label = required_tier_display(min_tier);
    AppError::Forbidden(format!(
        "Fitur {context_label} saat ini diatur Admin untuk akun Coffee Labs {tier_label} atau lebih tinggi."
    ))
}

pub async fn ensure_broadcast_access(
    state: &AppState,
    claims: &JwtClaims,
) -> AppResult<(String, String)> {
    let (tier, role) = resolve_live_user_tier_and_role(&state.pool, claims).await;
    let cfg = &state.admin_control.load_snapshot().live_brew_config;
    if !role.trim().eq_ignore_ascii_case("admin") && !cfg.is_live_brew_enabled {
        return Err(format_gate_error(
            &cfg.custom_upsell_message,
            &cfg.broadcast_min_tier,
            "Siaran Live Brew",
        ));
    }
    if !cfg.can_access_broadcast(&role, &tier) {
        return Err(format_gate_error(
            &cfg.custom_upsell_message,
            &cfg.broadcast_min_tier,
            "Siaran Live Brew",
        ));
    }
    Ok((tier, role))
}

pub async fn ensure_table_studio_access(
    state: &AppState,
    claims: &JwtClaims,
) -> AppResult<(String, String, i32)> {
    let (tier, role) = resolve_live_user_tier_and_role(&state.pool, claims).await;
    let cfg = &state.admin_control.load_snapshot().live_brew_config;
    if !role.trim().eq_ignore_ascii_case("admin") && !cfg.is_live_brew_enabled {
        return Err(format_gate_error(
            &cfg.custom_upsell_message,
            &cfg.table_qr_studio_min_tier,
            "Studio Meja & QR Kafe",
        ));
    }
    if !cfg.can_access_table_studio(&role, &tier) {
        return Err(format_gate_error(
            &cfg.custom_upsell_message,
            &cfg.table_qr_studio_min_tier,
            "Studio Meja & QR Kafe",
        ));
    }
    let max_seats = cfg.max_seats_for(&role, &tier);
    Ok((tier, role, max_seats))
}

pub async fn ensure_seat_quota(
    pool: &PgPool,
    store_id: Uuid,
    adding_count: usize,
    max_seats: i32,
) -> AppResult<()> {
    let existing = branding_seat_repo::list_seats_for_store(pool, store_id).await?;
    let limit = usize::try_from(max_seats.max(1)).unwrap_or(100);
    if existing.len().saturating_add(adding_count) > limit {
        return Err(AppError::Forbidden(format!(
            "Kuota maksimal {max_seats} meja QR untuk tier akun Anda telah tercapai ({} aktif). Upgrade paket atau hubungi Admin.",
            existing.len()
        )));
    }
    Ok(())
}
