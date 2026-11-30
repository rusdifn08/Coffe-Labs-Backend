use std::sync::Arc;

use chrono::{TimeZone, Utc};
use uuid::Uuid;

use crate::modules::waiter_call::{
    error::WaiterCallError,
    models::{WaiterCallReason, WaiterCallSettingsRow, WaiterCallStatus},
    protocol::{GuestSseEvent, WaiterWsFrame},
    services::{anti_prank_guard, realtime_bell_hub::RealtimeBellHub},
};

fn sample_settings(geofence: bool, lat: Option<f64>, lng: Option<f64>) -> WaiterCallSettingsRow {
    WaiterCallSettingsRow {
        store_id: Uuid::new_v4(),
        is_enabled: true,
        default_quick_reply_message: "Baik, Ditunggu!".to_string(),
        secondary_quick_reply_message: "Mohon tunggu 2 menit, kami segera datang!".to_string(),
        escalation_timeout_sec: 45,
        cooldown_after_resolve_sec: 90,
        enforce_operating_hours: false,
        open_time_local: "08:00".to_string(),
        close_time_local: "23:00".to_string(),
        timezone_iana: "Asia/Jakarta".to_string(),
        require_geofence_check: geofence,
        store_lat: lat,
        store_lng: lng,
        max_geofence_meters: 150,
        ringtone_profile: "CAFE_BELL_CHIME".to_string(),
        mute_when_aod_kiosk_active: false,
        updated_at: Utc::now(),
    }
}

#[test]
fn haversine_and_geofence_guard_enforce_150m_radius() {
    let settings = sample_settings(true, Some(-6.9175), Some(107.6191));
    assert!(anti_prank_guard::check_geofence(&settings, Some(-6.9178), Some(107.6193)).is_ok());

    let missing = anti_prank_guard::check_geofence(&settings, None, None);
    assert!(matches!(missing, Err(WaiterCallError::GeofenceRequired)));

    let far = anti_prank_guard::check_geofence(&settings, Some(-6.9200), Some(107.6210));
    assert!(matches!(far, Err(WaiterCallError::GeofenceOutOfRange { .. })));

    let disabled = sample_settings(false, Some(-6.9175), Some(107.6191));
    assert!(anti_prank_guard::check_geofence(&disabled, None, None).is_ok());
}

#[test]
fn operating_hours_handles_normal_and_overnight_windows() {
    // 10:00 WIB = 03:00 UTC
    let morning_utc = Utc.with_ymd_and_hms(2026, 11, 30, 3, 0, 0).unwrap();
    assert!(anti_prank_guard::is_within_operating_hours("08:00", "22:00", "Asia/Jakarta", morning_utc));

    // 02:00 WIB = 19:00 UTC previous day
    let late_night_utc = Utc.with_ymd_and_hms(2026, 11, 29, 19, 0, 0).unwrap();
    assert!(!anti_prank_guard::is_within_operating_hours("08:00", "22:00", "Asia/Jakarta", late_night_utc));
    assert!(anti_prank_guard::is_within_operating_hours("18:00", "03:00", "Asia/Jakarta", late_night_utc));
}

#[test]
fn ip_burst_rate_limit_blocks_excessive_ringing() {
    let hub = RealtimeBellHub::new(None);
    let ip_hash = anti_prank_guard::hash_ip("203.0.113.42");
    for _ in 0..15 {
        assert!(anti_prank_guard::check_ip_rate_limit(&hub, &ip_hash).is_ok());
    }
    assert!(matches!(
        anti_prank_guard::check_ip_rate_limit(&hub, &ip_hash),
        Err(WaiterCallError::RateLimited)
    ));
}

#[tokio::test]
async fn realtime_hub_broadcasts_stop_ring_and_quick_reply() {
    let hub = RealtimeBellHub::new(None);
    let store_id = Uuid::new_v4();
    let call_id = Uuid::new_v4();

    let mut store_rx = hub.subscribe_store(store_id);
    let mut guest_rx = hub.subscribe_guest(call_id);
    let now = Utc::now();

    hub.broadcast_store(
        store_id,
        Arc::new(WaiterWsFrame::CallClaimedStopRing {
            call_id,
            claimed_by_name: "Barista Raka".to_string(),
            quick_reply_message: "Baik, Ditunggu!".to_string(),
            acknowledged_at: now,
            ack_latency_ms: 420,
        }),
    );
    hub.broadcast_guest(
        call_id,
        Arc::new(GuestSseEvent::Acknowledged {
            call_id,
            quick_reply_message: "Baik, Ditunggu!".to_string(),
            claimed_by_name: "Barista Raka".to_string(),
            acknowledged_at: now,
        }),
    );

    let ws_frame = store_rx.recv().await.unwrap();
    let ws_json = serde_json::to_string(ws_frame.as_ref()).unwrap();
    assert!(ws_json.contains("CALL_CLAIMED_STOP_RING"));
    assert!(ws_json.contains("Barista Raka"));

    let sse_ev = guest_rx.recv().await.unwrap();
    let sse_json = serde_json::to_string(sse_ev.as_ref()).unwrap();
    assert!(sse_json.contains("ACKNOWLEDGED"));
    assert!(sse_json.contains("Baik, Ditunggu!"));
    assert_eq!(WaiterCallReason::from_lossy("request_bill"), WaiterCallReason::RequestBill);
    assert_eq!(WaiterCallStatus::from_lossy("acknowledged"), WaiterCallStatus::Acknowledged);
    assert!(WaiterCallStatus::Ringing.can_claim());
    assert!(WaiterCallStatus::EscalatedUrgent.can_claim());
    assert!(!WaiterCallStatus::Acknowledged.can_claim());
    assert!(!WaiterCallStatus::Resolved.can_claim());
}
