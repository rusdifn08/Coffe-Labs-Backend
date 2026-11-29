use serde_json::json;
use uuid::Uuid;

use crate::modules::live_brew::{
    mirror_dto::LiveSessionMirrorSnapshot,
    mirror_protocol::{BrewerMirrorCommand, LiveBrewMirrorPhase, LiveTimerStatus},
    services::mirror_state_machine::apply_mirror_command,
    table_order_dto::{OrderItemStationKind, TableOrderItemStatus, TableOrderOverallStatus},
};

fn mock_snapshot() -> LiveSessionMirrorSnapshot {
    LiveSessionMirrorSnapshot {
        session_id: Uuid::now_v7(),
        share_code: "7000000001234".to_string(),
        share_url: "https://brewingcoffee.vercel.app/livebrew/kopi-senja/meja-04".to_string(),
        deep_link_url: "coffeelabs://livebrew/kopi-senja/meja-04".to_string(),
        is_business_session: true,
        store_id: Some(Uuid::now_v7()),
        seat_id: Some(Uuid::now_v7()),
        pos_order_id: None,
        pos_order_number: Some("ORD-042".to_string()),
        pos_order_status: Some("QUEUED".to_string()),
        brewer_display_name: "risaha15".to_string(),
        brewer_avatar_url: None,
        customer_name: "Andi".to_string(),
        phase: LiveBrewMirrorPhase::BrewerSelectingRecipe,
        phase_label_id: LiveBrewMirrorPhase::BrewerSelectingRecipe.label_id().to_string(),
        state_version: 1,
        selected_method_id: None,
        selected_method_name: None,
        selected_recipe_id: None,
        selected_recipe_title: None,
        recipe_snapshot_json: json!({}),
        selected_bean_id: None,
        bean_snapshot_json: json!({}),
        timer_status: LiveTimerStatus::Idle,
        timer_accumulated_ms: 0,
        timer_anchor_server_ms: None,
        current_step_index: 0,
        current_weight_g: 0.0,
        current_flow_rate_ml_s: 0.0,
        current_temp_c: 92.0,
        telemetry_curve_json: json!([]),
        cheers_count: 0,
        active_viewers_count: 1,
        server_epoch_ms: 1_000_000,
    }
}

#[test]
fn table_order_enums_roundtrip_and_indonesian_labels() {
    let stations = [
        OrderItemStationKind::KitchenFood,
        OrderItemStationKind::PastryBakery,
        OrderItemStationKind::BarDrink,
        OrderItemStationKind::ManualBrewLive,
    ];
    for s in stations {
        assert_eq!(OrderItemStationKind::from_str_lossy(s.as_db_str()), s);
    }

    let statuses = [
        TableOrderItemStatus::Queued,
        TableOrderItemStatus::Cooking,
        TableOrderItemStatus::Preparing,
        TableOrderItemStatus::BrewingLive,
        TableOrderItemStatus::Plating,
        TableOrderItemStatus::ReadyToServe,
        TableOrderItemStatus::Served,
        TableOrderItemStatus::Cancelled,
    ];
    for st in statuses {
        assert_eq!(TableOrderItemStatus::from_str_lossy(st.as_db_str()), st);
        assert!(!st.label_id().is_empty());
    }

    assert_eq!(TableOrderOverallStatus::from_str_lossy("ALL_SERVED"), TableOrderOverallStatus::AllServed);
    assert_eq!(TableOrderOverallStatus::from_str_lossy("CLOSED_CLEARED"), TableOrderOverallStatus::ClosedCleared);
}

#[test]
fn mirror_state_machine_transitions_and_router_mount() {
    let mut snap = mock_snapshot();

    let ok1 = apply_mirror_command(
        &mut snap,
        &BrewerMirrorCommand::SelectRecipePreview {
            method_id: "v60".to_string(),
            method_name: "Hario V60".to_string(),
            recipe_id: None,
            recipe_title: "Tetsu Kasuya 4:6".to_string(),
            recipe_snapshot_json: json!({"coffeeWeightGrams": 20, "totalWaterWeightGrams": 300}),
        },
        1_001_000,
    );
    assert!(ok1);
    assert_eq!(snap.state_version, 2);

    let ok2 = apply_mirror_command(&mut snap, &BrewerMirrorCommand::TimerStartOrResume, 1_002_000);
    assert!(ok2);
    assert_eq!(snap.phase, LiveBrewMirrorPhase::BrewingActive);
    assert_eq!(snap.timer_status, LiveTimerStatus::Running);
    assert_eq!(snap.timer_anchor_server_ms, Some(1_002_000));

    let ok3 = apply_mirror_command(
        &mut snap,
        &BrewerMirrorCommand::CompleteAndServe {
            final_weight_g: 300.0,
            accuracy_score_pct: Some(98.5),
        },
        1_212_000,
    );
    assert!(ok3);
    assert_eq!(snap.phase, LiveBrewMirrorPhase::ServingReadyPassport);
    assert_eq!(snap.timer_status, LiveTimerStatus::Finished);
    assert_eq!(snap.timer_accumulated_ms, 210_000);

    // Ensure router builds cleanly with zero panics or overlapping paths
    let _router = super::routes::router();
}
