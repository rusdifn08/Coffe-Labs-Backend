use std::{collections::VecDeque, sync::Arc, time::{Duration, Instant}};

use dashmap::DashMap;
use fred::{clients::RedisPool, interfaces::PubsubInterface};
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::modules::waiter_call::protocol::{GuestSseEvent, WaiterWsFrame};

const CHANNEL_CAP: usize = 128;

pub struct RealtimeBellHub {
    pub redis_pool: Option<RedisPool>,
    store_channels: DashMap<Uuid, broadcast::Sender<Arc<WaiterWsFrame>>>,
    guest_channels: DashMap<Uuid, broadcast::Sender<Arc<GuestSseEvent>>>,
    ip_windows: DashMap<String, VecDeque<Instant>>,
}

impl RealtimeBellHub {
    pub fn new(redis_pool: Option<RedisPool>) -> Self {
        Self {
            redis_pool,
            store_channels: DashMap::new(),
            guest_channels: DashMap::new(),
            ip_windows: DashMap::new(),
        }
    }

    pub fn subscribe_store(&self, store_id: Uuid) -> broadcast::Receiver<Arc<WaiterWsFrame>> {
        self.store_channels
            .entry(store_id)
            .or_insert_with(|| broadcast::channel(CHANNEL_CAP).0)
            .subscribe()
    }

    pub fn subscribe_guest(&self, call_id: Uuid) -> broadcast::Receiver<Arc<GuestSseEvent>> {
        self.guest_channels
            .entry(call_id)
            .or_insert_with(|| broadcast::channel(CHANNEL_CAP).0)
            .subscribe()
    }

    pub fn broadcast_store(&self, store_id: Uuid, frame: Arc<WaiterWsFrame>) {
        if let Some(tx) = self.store_channels.get(&store_id) {
            let _ = tx.send(Arc::clone(&frame));
        }
        if let Some(pool) = self.redis_pool.clone() {
            tokio::spawn(async move {
                if let Ok(json) = serde_json::to_string(frame.as_ref()) {
                    let ch = format!("waiter:store:{store_id}");
                    let _ = tokio::time::timeout(
                        Duration::from_millis(80),
                        pool.next().publish::<i64, _, _>(ch, json),
                    )
                    .await;
                }
            });
        }
    }

    pub fn broadcast_guest(&self, call_id: Uuid, event: Arc<GuestSseEvent>) {
        if let Some(tx) = self.guest_channels.get(&call_id) {
            let _ = tx.send(Arc::clone(&event));
        }
        if let Some(pool) = self.redis_pool.clone() {
            tokio::spawn(async move {
                if let Ok(json) = serde_json::to_string(event.as_ref()) {
                    let ch = format!("waiter:guest:{call_id}");
                    let _ = tokio::time::timeout(
                        Duration::from_millis(80),
                        pool.next().publish::<i64, _, _>(ch, json),
                    )
                    .await;
                }
            });
        }
    }

    pub fn allow_ip_burst(&self, ip_hash: &str, max_per_minute: usize) -> bool {
        let now = Instant::now();
        let mut entry = self.ip_windows.entry(ip_hash.to_string()).or_default();
        while let Some(&front) = entry.front() {
            if now.duration_since(front) > Duration::from_secs(60) {
                entry.pop_front();
            } else {
                break;
            }
        }
        if entry.len() >= max_per_minute {
            return false;
        }
        entry.push_back(now);
        true
    }
}
