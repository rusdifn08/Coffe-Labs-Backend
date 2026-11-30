use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::modules::waiter_call::dto::{WaiterCallItemDto, WaiterCallPublicDto};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WaiterWsFrame {
    SnapshotSync {
        store_id: Uuid,
        calls: Vec<WaiterCallItemDto>,
        server_utc: DateTime<Utc>,
    },
    IncomingTableCall {
        call: WaiterCallItemDto,
    },
    CallEscalated {
        call_id: Uuid,
        seat_label: String,
        escalated_at: DateTime<Utc>,
    },
    CallClaimedStopRing {
        call_id: Uuid,
        claimed_by_name: String,
        quick_reply_message: String,
        acknowledged_at: DateTime<Utc>,
        ack_latency_ms: i32,
    },
    CallResolved {
        call_id: Uuid,
        resolved_at: DateTime<Utc>,
    },
    CallCancelledByGuest {
        call_id: Uuid,
    },
    Pong {
        server_utc: DateTime<Utc>,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WaiterClientCommand {
    Ping,
    Ack {
        call_id: Uuid,
        #[serde(default)]
        quick_reply_message: Option<String>,
    },
    Resolve {
        call_id: Uuid,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GuestSseEvent {
    Snapshot {
        call: WaiterCallPublicDto,
    },
    Ringing {
        call: WaiterCallPublicDto,
    },
    EscalatedUrgent {
        call_id: Uuid,
        escalated_at: DateTime<Utc>,
    },
    Acknowledged {
        call_id: Uuid,
        quick_reply_message: String,
        claimed_by_name: String,
        acknowledged_at: DateTime<Utc>,
    },
    Resolved {
        call_id: Uuid,
        resolved_at: DateTime<Utc>,
    },
    Cancelled {
        call_id: Uuid,
    },
    Expired {
        call_id: Uuid,
    },
}
