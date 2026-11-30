use chrono::{DateTime, NaiveTime, Utc};
use fred::{clients::RedisPool, interfaces::KeysInterface};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::time::Duration;
use uuid::Uuid;

use crate::modules::waiter_call::{
    error::WaiterCallError,
    models::WaiterCallSettingsRow,
    repositories::waiter_call_repo,
    services::realtime_bell_hub::RealtimeBellHub,
};

pub fn hash_ip(raw_ip: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw_ip.trim().as_bytes());
    hex::encode(hasher.finalize())
}

pub fn haversine_distance_meters(lat1: f64, lng1: f64, lat2: f64, lng2: f64) -> f64 {
    const R: f64 = 6_371_000.0;
    let d_lat = (lat2 - lat1).to_radians();
    let d_lng = (lng2 - lng1).to_radians();
    let a = (d_lat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (d_lng / 2.0).sin().powi(2);
    2.0 * R * a.sqrt().atan2((1.0 - a).sqrt())
}

pub fn is_within_operating_hours(
    open_hhmm: &str,
    close_hhmm: &str,
    tz_iana: &str,
    now_utc: DateTime<Utc>,
) -> bool {
    let tz: chrono_tz::Tz = tz_iana.parse().unwrap_or(chrono_tz::Asia::Jakarta);
    let local_time = now_utc.with_timezone(&tz).time();
    let open = NaiveTime::parse_from_str(open_hhmm, "%H:%M").ok();
    let close = NaiveTime::parse_from_str(close_hhmm, "%H:%M").ok();
    match (open, close) {
        (Some(o), Some(c)) if o <= c => local_time >= o && local_time <= c,
        (Some(o), Some(c)) => local_time >= o || local_time <= c,
        _ => true,
    }
}

pub fn check_geofence(
    settings: &WaiterCallSettingsRow,
    guest_lat: Option<f64>,
    guest_lng: Option<f64>,
) -> Result<(), WaiterCallError> {
    if !settings.require_geofence_check {
        return Ok(());
    }
    let (Some(slat), Some(slng)) = (settings.store_lat, settings.store_lng) else {
        return Ok(());
    };
    let (Some(glat), Some(glng)) = (guest_lat, guest_lng) else {
        return Err(WaiterCallError::GeofenceRequired);
    };
    let dist = haversine_distance_meters(slat, slng, glat, glng);
    if dist > f64::from(settings.max_geofence_meters) {
        return Err(WaiterCallError::GeofenceOutOfRange {
            distance_m: dist.round() as i64,
            max_m: settings.max_geofence_meters,
        });
    }
    Ok(())
}

pub fn check_ip_rate_limit(hub: &RealtimeBellHub, ip_hash: &str) -> Result<(), WaiterCallError> {
    if !hub.allow_ip_burst(ip_hash, 15) {
        return Err(WaiterCallError::RateLimited);
    }
    Ok(())
}

pub async fn check_cooldown(
    pool: &PgPool,
    redis: Option<&RedisPool>,
    seat_id: Uuid,
    cooldown_sec: i32,
) -> Result<(), WaiterCallError> {
    if cooldown_sec <= 0 {
        return Ok(());
    }
    if let Some(rp) = redis {
        let key = format!("waiter:cooldown:{seat_id}");
        if let Ok(Ok(ttl)) = tokio::time::timeout(
            Duration::from_millis(80),
            rp.next().ttl::<i64, _>(key),
        )
        .await
        {
            if ttl > 0 {
                return Err(WaiterCallError::CooldownActive { retry_after_sec: ttl });
            }
        }
    }
    if let Some(last_resolved) = waiter_call_repo::fetch_last_resolved_at_for_seat(pool, seat_id).await? {
        let elapsed = (Utc::now() - last_resolved).num_seconds();
        let rem = i64::from(cooldown_sec) - elapsed;
        if rem > 0 {
            return Err(WaiterCallError::CooldownActive { retry_after_sec: rem });
        }
    }
    Ok(())
}

pub async fn set_cooldown(redis: Option<&RedisPool>, seat_id: Uuid, cooldown_sec: i32) {
    if cooldown_sec <= 0 {
        return;
    }
    if let Some(rp) = redis {
        let key = format!("waiter:cooldown:{seat_id}");
        let exp = Some(fred::types::Expiration::EX(i64::from(cooldown_sec)));
        let _ = tokio::time::timeout(
            Duration::from_millis(80),
            rp.next().set::<(), _, _>(key, "1", exp, None, false),
        )
        .await;
    }
}
