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
        #[serde(default)]
        staff_name: Option<String>,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ack_command_deserializes_with_and_without_staff_name() {
        let id = Uuid::now_v7();
        let without_staff = serde_json::json!({
            "type": "ACK",
            "call_id": id,
            "quick_reply_message": "Baik, Ditunggu!"
        })
        .to_string();
        let parsed_a: WaiterClientCommand = serde_json::from_str(&without_staff).unwrap();
        match parsed_a {
            WaiterClientCommand::Ack {
                call_id,
                quick_reply_message,
                staff_name,
            } => {
                assert_eq!(call_id, id);
                assert_eq!(quick_reply_message.as_deref(), Some("Baik, Ditunggu!"));
                assert_eq!(staff_name, None);
            }
            _ => panic!("expected Ack command"),
        }

        let with_staff = serde_json::json!({
            "type": "ACK",
            "call_id": id,
            "quick_reply_message": "Segera datang",
            "staff_name": "Admin Rusdi"
        })
        .to_string();
        let parsed_b: WaiterClientCommand = serde_json::from_str(&with_staff).unwrap();
        match parsed_b {
            WaiterClientCommand::Ack {
                call_id,
                quick_reply_message,
                staff_name,
            } => {
                assert_eq!(call_id, id);
                assert_eq!(quick_reply_message.as_deref(), Some("Segera datang"));
                assert_eq!(staff_name.as_deref(), Some("Admin Rusdi"));
            }
            _ => panic!("expected Ack command"),
        }
    }
}
