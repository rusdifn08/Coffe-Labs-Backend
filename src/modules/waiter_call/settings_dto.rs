use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::modules::waiter_call::models::WaiterCallSettingsRow;

#[derive(Debug, Clone, Deserialize)]
pub struct AckCallRequest {
    #[serde(default)]
    pub quick_reply_message: Option<String>,
    #[serde(default)]
    pub staff_name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResolveCallRequest {
    #[serde(default)]
    #[allow(dead_code)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TestRingRequest {
    #[serde(default)]
    pub seat_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaiterCallSettingsDto {
    pub store_id: Uuid,
    pub is_enabled: bool,
    pub default_quick_reply_message: String,
    pub secondary_quick_reply_message: String,
    pub escalation_timeout_sec: i32,
    pub cooldown_after_resolve_sec: i32,
    pub enforce_operating_hours: bool,
    pub open_time_local: String,
    pub close_time_local: String,
    pub timezone_iana: String,
    pub require_geofence_check: bool,
    pub store_lat: Option<f64>,
    pub store_lng: Option<f64>,
    pub max_geofence_meters: i32,
    pub ringtone_profile: String,
    pub mute_when_aod_kiosk_active: bool,
}

impl From<&WaiterCallSettingsRow> for WaiterCallSettingsDto {
    fn from(r: &WaiterCallSettingsRow) -> Self {
        Self {
            store_id: r.store_id,
            is_enabled: r.is_enabled,
            default_quick_reply_message: r.default_quick_reply_message.clone(),
            secondary_quick_reply_message: r.secondary_quick_reply_message.clone(),
            escalation_timeout_sec: r.escalation_timeout_sec,
            cooldown_after_resolve_sec: r.cooldown_after_resolve_sec,
            enforce_operating_hours: r.enforce_operating_hours,
            open_time_local: r.open_time_local.clone(),
            close_time_local: r.close_time_local.clone(),
            timezone_iana: r.timezone_iana.clone(),
            require_geofence_check: r.require_geofence_check,
            store_lat: r.store_lat,
            store_lng: r.store_lng,
            max_geofence_meters: r.max_geofence_meters,
            ringtone_profile: r.ringtone_profile.clone(),
            mute_when_aod_kiosk_active: r.mute_when_aod_kiosk_active,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateWaiterCallSettingsRequest {
    pub is_enabled: bool,
    pub default_quick_reply_message: String,
    pub secondary_quick_reply_message: String,
    pub escalation_timeout_sec: i32,
    pub cooldown_after_resolve_sec: i32,
    pub enforce_operating_hours: bool,
    pub open_time_local: String,
    pub close_time_local: String,
    pub timezone_iana: String,
    pub require_geofence_check: bool,
    pub store_lat: Option<f64>,
    pub store_lng: Option<f64>,
    pub max_geofence_meters: i32,
    pub ringtone_profile: String,
    pub mute_when_aod_kiosk_active: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct WaiterCallAnalyticsDto {
    pub total_calls_today: i64,
    pub active_calls_now: i64,
    pub escalated_calls_today: i64,
    pub resolved_calls_today: i64,
    pub avg_ack_latency_ms: i64,
    pub avg_resolution_ms: i64,
    pub fastest_ack_ms: Option<i32>,
}
