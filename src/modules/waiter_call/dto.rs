use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::modules::waiter_call::models::{TableWaiterCallRow, WaiterCallReason};
pub use crate::modules::waiter_call::settings_dto::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaiterCallPublicDto {
    pub id: Uuid,
    pub store_id: Uuid,
    pub seat_id: Uuid,
    pub seat_label: String,
    pub zone_area: String,
    pub reason_kind: String,
    pub reason_label: String,
    pub guest_note: Option<String>,
    pub status: String,
    pub ring_count: i16,
    pub quick_reply_message: Option<String>,
    pub claimed_by_name: Option<String>,
    pub created_at: DateTime<Utc>,
    pub escalated_at: Option<DateTime<Utc>>,
    pub acknowledged_at: Option<DateTime<Utc>>,
    pub resolved_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaiterCallItemDto {
    pub id: Uuid,
    pub store_id: Uuid,
    pub seat_id: Uuid,
    pub seat_label: String,
    pub zone_area: String,
    pub reason_kind: String,
    pub reason_label: String,
    pub guest_note: Option<String>,
    pub status: String,
    pub ring_count: i16,
    pub quick_reply_message: Option<String>,
    pub claimed_by_name: Option<String>,
    pub created_at: DateTime<Utc>,
    pub escalated_at: Option<DateTime<Utc>>,
    pub acknowledged_at: Option<DateTime<Utc>>,
    pub ack_latency_ms: Option<i32>,
}

impl WaiterCallPublicDto {
    pub fn from_row(r: &TableWaiterCallRow) -> Self {
        let reason = WaiterCallReason::from_lossy(&r.reason_kind);
        Self {
            id: r.id,
            store_id: r.store_id,
            seat_id: r.seat_id,
            seat_label: r.seat_label_snapshot.clone(),
            zone_area: r.zone_area_snapshot.clone(),
            reason_kind: reason.as_str().to_string(),
            reason_label: reason.label_id().to_string(),
            guest_note: r.guest_note.clone(),
            status: r.status.clone(),
            ring_count: r.ring_count,
            quick_reply_message: r.quick_reply_message.clone(),
            claimed_by_name: r.claimed_by_name.clone(),
            created_at: r.created_at,
            escalated_at: r.escalated_at,
            acknowledged_at: r.acknowledged_at,
            resolved_at: r.resolved_at,
        }
    }
}

impl WaiterCallItemDto {
    pub fn from_row(r: &TableWaiterCallRow) -> Self {
        let reason = WaiterCallReason::from_lossy(&r.reason_kind);
        Self {
            id: r.id,
            store_id: r.store_id,
            seat_id: r.seat_id,
            seat_label: r.seat_label_snapshot.clone(),
            zone_area: r.zone_area_snapshot.clone(),
            reason_kind: reason.as_str().to_string(),
            reason_label: reason.label_id().to_string(),
            guest_note: r.guest_note.clone(),
            status: r.status.clone(),
            ring_count: r.ring_count,
            quick_reply_message: r.quick_reply_message.clone(),
            claimed_by_name: r.claimed_by_name.clone(),
            created_at: r.created_at,
            escalated_at: r.escalated_at,
            acknowledged_at: r.acknowledged_at,
            ack_latency_ms: r.ack_latency_ms,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicSeatResolveDto {
    pub store_id: Uuid,
    pub seat_id: Uuid,
    pub cafe_slug: String,
    pub seat_slug: String,
    pub cafe_display_name: String,
    pub logo_url: Option<String>,
    pub primary_color_hex: String,
    pub accent_color_hex: String,
    pub seat_label: String,
    pub zone_area: String,
    pub wifi_ssid: Option<String>,
    pub wifi_password: Option<String>,
    pub is_enabled: bool,
    pub is_open_now: bool,
    pub require_geofence_check: bool,
    pub max_geofence_meters: i32,
    pub cooldown_after_resolve_sec: i32,
    pub default_quick_reply_message: String,
    pub live_brew_url: String,
    pub active_call: Option<WaiterCallPublicDto>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PublicRingRequest {
    pub cafe_slug: String,
    pub seat_slug: String,
    #[serde(default)]
    pub reason_kind: Option<String>,
    #[serde(default)]
    pub guest_note: Option<String>,
    #[serde(default)]
    pub guest_lat: Option<f64>,
    #[serde(default)]
    pub guest_lng: Option<f64>,
    #[serde(default)]
    pub guest_session_token: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicRingResponse {
    pub call: WaiterCallPublicDto,
    pub guest_session_token: String,
    pub is_existing_call: bool,
    pub sse_stream_url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PublicCancelRequest {
    pub guest_session_token: String,
}
