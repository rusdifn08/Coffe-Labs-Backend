use std::sync::OnceLock;

use chrono::{Duration, NaiveDateTime, Utc};
use dashmap::DashMap;
use fred::{interfaces::KeysInterface, prelude::Expiration};
use uuid::Uuid;

use crate::{core::AppState, modules::voice_recipe::dto::VoiceQuotaDto};

static LOCAL_COOLDOWNS: OnceLock<DashMap<String, i64>> = OnceLock::new();
static LOCAL_DAILY_QUOTA: OnceLock<DashMap<String, i32>> = OnceLock::new();

fn cooldown_map() -> &'static DashMap<String, i64> {
    LOCAL_COOLDOWNS.get_or_init(DashMap::new)
}

fn quota_map() -> &'static DashMap<String, i32> {
    LOCAL_DAILY_QUOTA.get_or_init(DashMap::new)
}

pub fn daily_limit_for_tier(tier: &str, role: &str) -> i32 {
    if role.trim().eq_ignore_ascii_case("admin") {
        return 50;
    }
    match tier.trim().to_ascii_lowercase().as_str() {
        "business" | "enterprise" => 25,
        "pro" => 10,
        _ => 3,
    }
}

fn wib_date_and_ttl() -> (String, i64) {
    let wib = Utc::now() + Duration::hours(7);
    let date_key = wib.format("%Y-%m-%d").to_string();
    let tomorrow: NaiveDateTime = (wib.date_naive() + Duration::days(1))
        .and_hms_opt(0, 0, 5)
        .unwrap_or_else(|| wib.naive_utc());
    let secs = (tomorrow - wib.naive_utc()).num_seconds().clamp(60, 90_000);
    (date_key, secs)
}

pub async fn get_quota_status(
    state: &AppState,
    user_id: Uuid,
    tier: &str,
    role: &str,
) -> VoiceQuotaDto {
    let limit = daily_limit_for_tier(tier, role);
    let (day, _) = wib_date_and_ttl();
    let redis_key = format!("voice:quota:{user_id}:{day}");
    let used = if let Some(rp) = state.redis.active_pool() {
        rp.next()
            .get::<Option<i32>, _>(&redis_key)
            .await
            .ok()
            .flatten()
            .unwrap_or_else(|| quota_map().get(&redis_key).map(|v| *v).unwrap_or(0))
    } else {
        quota_map().get(&redis_key).map(|v| *v).unwrap_or(0)
    };
    VoiceQuotaDto {
        tier: tier.to_string(),
        daily_limit: limit,
        used_today: used,
        remaining_today: (limit - used).max(0),
    }
}

pub async fn consume_daily_quota(
    state: &AppState,
    user_id: Uuid,
    tier: &str,
    role: &str,
) -> Result<VoiceQuotaDto, VoiceQuotaDto> {
    let limit = daily_limit_for_tier(tier, role);
    let (day, ttl_secs) = wib_date_and_ttl();
    let redis_key = format!("voice:quota:{user_id}:{day}");

    let used = if let Some(rp) = state.redis.active_pool() {
        match rp.next().incr::<i64, _>(&redis_key).await {
            Ok(val) => {
                if val == 1 {
                    let _ = rp.next().expire::<i64, _>(&redis_key, ttl_secs).await;
                }
                val as i32
            }
            Err(_) => bump_local_quota(&redis_key),
        }
    } else {
        bump_local_quota(&redis_key)
    };

    let dto = VoiceQuotaDto {
        tier: tier.to_string(),
        daily_limit: limit,
        used_today: used,
        remaining_today: (limit - used).max(0),
    };
    if used > limit {
        Err(dto)
    } else {
        Ok(dto)
    }
}

fn bump_local_quota(key: &str) -> i32 {
    let mut entry = quota_map().entry(key.to_string()).or_insert(0);
    *entry += 1;
    *entry
}

pub async fn is_provider_open(state: &AppState, provider: &str) -> bool {
    let key = format!("voice:cb:open:{provider}");
    let now = Utc::now().timestamp();
    if let Some(until) = cooldown_map().get(&key).map(|v| *v) {
        if until > now {
            return true;
        }
    }
    if let Some(rp) = state.redis.active_pool() {
        if let Ok(exists) = rp.next().exists::<bool, _>(&key).await {
            return exists;
        }
    }
    false
}

pub async fn trip_provider_cooldown(state: &AppState, provider: &str, secs: i64) {
    let safe_secs = secs.clamp(15, 3600);
    let key = format!("voice:cb:open:{provider}");
    cooldown_map().insert(key.clone(), Utc::now().timestamp() + safe_secs);
    if let Some(rp) = state.redis.active_pool() {
        let _: Result<String, _> = rp
            .next()
            .set(&key, "1", Some(Expiration::EX(safe_secs)), None, false)
            .await;
    }
}
