use sqlx::PgPool;
use uuid::Uuid;

use crate::modules::waiter_call::{
    dto::UpdateWaiterCallSettingsRequest,
    error::WaiterCallError,
    models::{ResolvedSeatTargetRow, WaiterCallSettingsRow},
};

pub async fn get_or_create_settings(
    pool: &PgPool,
    store_id: Uuid,
) -> Result<WaiterCallSettingsRow, WaiterCallError> {
    sqlx::query(
        r#"
        INSERT INTO business_waiter_call_settings (store_id)
        VALUES ($1)
        ON CONFLICT (store_id) DO NOTHING
        "#,
    )
    .bind(store_id)
    .execute(pool)
    .await?;

    let row = sqlx::query_as::<_, WaiterCallSettingsRow>(
        "SELECT * FROM business_waiter_call_settings WHERE store_id = $1",
    )
    .bind(store_id)
    .fetch_one(pool)
    .await?;
    Ok(row)
}

pub async fn upsert_settings(
    pool: &PgPool,
    store_id: Uuid,
    req: &UpdateWaiterCallSettingsRequest,
) -> Result<WaiterCallSettingsRow, WaiterCallError> {
    let default_msg = sanitize_msg(&req.default_quick_reply_message, "Baik, Ditunggu!");
    let secondary_msg = sanitize_msg(
        &req.secondary_quick_reply_message,
        "Mohon tunggu 2 menit, kami segera datang!",
    );
    let esc_sec = req.escalation_timeout_sec.clamp(15, 180);
    let cd_sec = req.cooldown_after_resolve_sec.clamp(15, 600);
    let max_m = req.max_geofence_meters.clamp(30, 1000);
    let open_hhmm = sanitize_hhmm(&req.open_time_local, "08:00");
    let close_hhmm = sanitize_hhmm(&req.close_time_local, "23:00");
    let tz = if req.timezone_iana.trim().is_empty() {
        "Asia/Jakarta"
    } else {
        req.timezone_iana.trim()
    };
    let ring = if req.ringtone_profile.trim().is_empty() {
        "CAFE_BELL_CHIME"
    } else {
        req.ringtone_profile.trim()
    };

    let row = sqlx::query_as::<_, WaiterCallSettingsRow>(
        r#"
        INSERT INTO business_waiter_call_settings (
            store_id, is_enabled, default_quick_reply_message, secondary_quick_reply_message,
            escalation_timeout_sec, cooldown_after_resolve_sec, enforce_operating_hours,
            open_time_local, close_time_local, timezone_iana, require_geofence_check,
            store_lat, store_lng, max_geofence_meters, ringtone_profile, mute_when_aod_kiosk_active,
            updated_at
        )
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,NOW())
        ON CONFLICT (store_id) DO UPDATE SET
            is_enabled = EXCLUDED.is_enabled,
            default_quick_reply_message = EXCLUDED.default_quick_reply_message,
            secondary_quick_reply_message = EXCLUDED.secondary_quick_reply_message,
            escalation_timeout_sec = EXCLUDED.escalation_timeout_sec,
            cooldown_after_resolve_sec = EXCLUDED.cooldown_after_resolve_sec,
            enforce_operating_hours = EXCLUDED.enforce_operating_hours,
            open_time_local = EXCLUDED.open_time_local,
            close_time_local = EXCLUDED.close_time_local,
            timezone_iana = EXCLUDED.timezone_iana,
            require_geofence_check = EXCLUDED.require_geofence_check,
            store_lat = EXCLUDED.store_lat,
            store_lng = EXCLUDED.store_lng,
            max_geofence_meters = EXCLUDED.max_geofence_meters,
            ringtone_profile = EXCLUDED.ringtone_profile,
            mute_when_aod_kiosk_active = EXCLUDED.mute_when_aod_kiosk_active,
            updated_at = NOW()
        RETURNING *
        "#,
    )
    .bind(store_id)
    .bind(req.is_enabled)
    .bind(default_msg)
    .bind(secondary_msg)
    .bind(esc_sec)
    .bind(cd_sec)
    .bind(req.enforce_operating_hours)
    .bind(open_hhmm)
    .bind(close_hhmm)
    .bind(tz)
    .bind(req.require_geofence_check)
    .bind(req.store_lat)
    .bind(req.store_lng)
    .bind(max_m)
    .bind(ring)
    .bind(req.mute_when_aod_kiosk_active)
    .fetch_one(pool)
    .await?;

    Ok(row)
}

pub async fn resolve_seat_by_slugs(
    pool: &PgPool,
    cafe_slug: &str,
    seat_slug: &str,
) -> Result<Option<ResolvedSeatTargetRow>, WaiterCallError> {
    let row = sqlx::query_as::<_, ResolvedSeatTargetRow>(
        r#"
        SELECT
            b.store_id, b.owner_user_id, b.cafe_slug, b.cafe_display_name,
            b.logo_cloudinary_url, b.primary_color_hex, b.accent_color_hex,
            b.wifi_ssid, b.wifi_password,
            s.id AS seat_id, s.seat_label, s.seat_slug, s.zone_area
        FROM business_livebrew_branding b
        JOIN business_cafe_seats s ON s.store_id = b.store_id
        WHERE LOWER(b.cafe_slug) = LOWER($1)
          AND LOWER(s.seat_slug) = LOWER($2)
          AND s.is_active = TRUE
        LIMIT 1
        "#,
    )
    .bind(cafe_slug.trim())
    .bind(seat_slug.trim())
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

pub async fn fetch_store_owner(
    pool: &PgPool,
    store_id: Uuid,
) -> Result<Option<(Uuid, String)>, WaiterCallError> {
    let row = sqlx::query_as::<_, (Uuid, String)>(
        "SELECT owner_user_id, cafe_display_name FROM business_livebrew_branding WHERE store_id = $1",
    )
    .bind(store_id)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

fn sanitize_msg(raw: &str, fallback: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.chars().take(120).collect()
    }
}

fn sanitize_hhmm(raw: &str, fallback: &str) -> String {
    let t = raw.trim();
    if t.len() == 5 && t.as_bytes().get(2) == Some(&b':') {
        t.to_string()
    } else {
        fallback.to_string()
    }
}
