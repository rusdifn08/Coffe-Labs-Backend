use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WaiterCallReason {
    GeneralAssistance,
    ExtraOrder,
    RequestBill,
    WaterOrTissue,
    CleanTable,
}

impl WaiterCallReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GeneralAssistance => "GENERAL_ASSISTANCE",
            Self::ExtraOrder => "EXTRA_ORDER",
            Self::RequestBill => "REQUEST_BILL",
            Self::WaterOrTissue => "WATER_OR_TISSUE",
            Self::CleanTable => "CLEAN_TABLE",
        }
    }

    pub fn from_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_uppercase().as_str() {
            "EXTRA_ORDER" => Self::ExtraOrder,
            "REQUEST_BILL" => Self::RequestBill,
            "WATER_OR_TISSUE" => Self::WaterOrTissue,
            "CLEAN_TABLE" => Self::CleanTable,
            _ => Self::GeneralAssistance,
        }
    }

    pub fn label_id(self) -> &'static str {
        match self {
            Self::GeneralAssistance => "Bantuan Umum",
            Self::ExtraOrder => "Pesan Tambahan",
            Self::RequestBill => "Minta Bill",
            Self::WaterOrTissue => "Minta Air / Tisu",
            Self::CleanTable => "Bersihkan Meja",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WaiterCallStatus {
    Ringing,
    EscalatedUrgent,
    Acknowledged,
    Resolved,
    CancelledByGuest,
    Expired,
}

impl WaiterCallStatus {
    pub fn can_claim(self) -> bool {
        matches!(self, Self::Ringing | Self::EscalatedUrgent)
    }

    #[allow(dead_code)]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ringing => "RINGING",
            Self::EscalatedUrgent => "ESCALATED_URGENT",
            Self::Acknowledged => "ACKNOWLEDGED",
            Self::Resolved => "RESOLVED",
            Self::CancelledByGuest => "CANCELLED_BY_GUEST",
            Self::Expired => "EXPIRED",
        }
    }

    pub fn from_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_uppercase().as_str() {
            "ESCALATED_URGENT" => Self::EscalatedUrgent,
            "ACKNOWLEDGED" => Self::Acknowledged,
            "RESOLVED" => Self::Resolved,
            "CANCELLED_BY_GUEST" => Self::CancelledByGuest,
            "EXPIRED" => Self::Expired,
            _ => Self::Ringing,
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WaiterCallSettingsRow {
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
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TableWaiterCallRow {
    pub id: Uuid,
    pub store_id: Uuid,
    pub seat_id: Uuid,
    pub seat_label_snapshot: String,
    pub zone_area_snapshot: String,
    pub reason_kind: String,
    pub guest_note: Option<String>,
    pub guest_session_token: String,
    pub status: String,
    pub ring_count: i16,
    pub quick_reply_message: Option<String>,
    pub claimed_by_user_id: Option<Uuid>,
    pub claimed_by_name: Option<String>,
    pub created_at: DateTime<Utc>,
    pub escalated_at: Option<DateTime<Utc>>,
    pub acknowledged_at: Option<DateTime<Utc>>,
    pub resolved_at: Option<DateTime<Utc>>,
    pub ack_latency_ms: Option<i32>,
    pub total_resolution_ms: Option<i32>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ResolvedSeatTargetRow {
    pub store_id: Uuid,
    pub owner_user_id: Uuid,
    pub cafe_slug: String,
    pub cafe_display_name: String,
    pub logo_cloudinary_url: Option<String>,
    pub primary_color_hex: String,
    pub accent_color_hex: String,
    pub wifi_ssid: Option<String>,
    pub wifi_password: Option<String>,
    pub seat_id: Uuid,
    pub seat_label: String,
    pub seat_slug: String,
    pub zone_area: String,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WaiterAnalyticsRow {
    pub total_calls_today: i64,
    pub active_calls_now: i64,
    pub escalated_calls_today: i64,
    pub resolved_calls_today: i64,
    pub avg_ack_latency_ms: Option<f64>,
    pub avg_resolution_ms: Option<f64>,
    pub fastest_ack_ms: Option<i32>,
}
