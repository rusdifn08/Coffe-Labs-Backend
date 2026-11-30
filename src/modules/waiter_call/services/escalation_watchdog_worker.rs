use std::{sync::Arc, time::Duration};

use chrono::Utc;
use tracing::{debug, info};

use crate::{
    core::AppState,
    modules::waiter_call::{
        protocol::{GuestSseEvent, WaiterWsFrame},
        repositories::{waiter_call_repo, waiter_settings_repo},
        services::waiter_fcm_service,
    },
};

pub fn spawn_escalation_watchdog(state: AppState) {
    tokio::spawn(async move {
        info!("🔔 Waiter Call Escalation Watchdog aktif (interval 5 detik).");
        let mut ticker = tokio::time::interval(Duration::from_secs(5));
        loop {
            ticker.tick().await;
            run_tick(&state).await;
        }
    });
}

async fn run_tick(state: &AppState) {
    match waiter_call_repo::escalate_due_calls(&state.pool).await {
        Ok(rows) => {
            for row in rows {
                let escalated_at = row.escalated_at.unwrap_or_else(Utc::now);
                state.waiter_bell_hub.broadcast_store(
                    row.store_id,
                    Arc::new(WaiterWsFrame::CallEscalated {
                        call_id: row.id,
                        seat_label: row.seat_label_snapshot.clone(),
                        escalated_at,
                    }),
                );
                state.waiter_bell_hub.broadcast_guest(
                    row.id,
                    Arc::new(GuestSseEvent::EscalatedUrgent {
                        call_id: row.id,
                        escalated_at,
                    }),
                );
                if let (Ok(Some((owner_id, _))), Ok(settings)) = (
                    waiter_settings_repo::fetch_store_owner(&state.pool, row.store_id).await,
                    waiter_settings_repo::get_or_create_settings(&state.pool, row.store_id).await,
                ) {
                    tokio::spawn(waiter_fcm_service::dispatch_ring_push(
                        state.clone(),
                        owner_id,
                        row,
                        settings,
                        true,
                    ));
                }
            }
        }
        Err(err) => debug!(error = %err, "Escalation watchdog check skipped"),
    }

    if let Ok(expired) = waiter_call_repo::expire_stale_calls(&state.pool).await {
        for row in expired {
            state.waiter_bell_hub.broadcast_store(
                row.store_id,
                Arc::new(WaiterWsFrame::CallCancelledByGuest { call_id: row.id }),
            );
            state.waiter_bell_hub.broadcast_guest(
                row.id,
                Arc::new(GuestSseEvent::Expired { call_id: row.id }),
            );
        }
    }
}
