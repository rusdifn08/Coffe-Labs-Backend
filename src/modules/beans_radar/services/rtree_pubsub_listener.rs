use std::sync::Arc;

use fred::{
    clients::SubscriberClient,
    interfaces::{ClientLike, EventInterface, PubsubInterface},
};
use moka::future::Cache;
use sqlx::PgPool;
use tracing::{info, warn};
use uuid::Uuid;

use crate::modules::beans_radar::{
    models::CoffeeRadarPlaceRow,
    services::rtree_memory_engine::RTreeMemoryEngine,
};

pub const RADAR_RTREE_RELOAD_CHANNEL: &str = "radar:rtree:reload";

/// Menjalankan background refresher 5 menit + listener Redis Pub/Sub real-time `< 2 detik`.
pub fn spawn_rtree_with_hot_reload(
    engine: Arc<RTreeMemoryEngine>,
    pool: PgPool,
    place_l1: Cache<Uuid, CoffeeRadarPlaceRow>,
    subscriber: Option<SubscriberClient>,
) {
    RTreeMemoryEngine::spawn_background_refresher(Arc::clone(&engine), pool.clone());

    let Some(sub) = subscriber else {
        return;
    };
    tokio::spawn(async move {
        let _keep = sub.clone();
        if let Err(err) = sub.wait_for_connect().await {
            warn!(error = %err, "Redis subscriber R*-Tree gagal konek.");
            return;
        }
        if let Err(err) = sub.subscribe(RADAR_RTREE_RELOAD_CHANNEL).await {
            warn!(error = %err, "Gagal subscribe radar:rtree:reload.");
            return;
        }
        let mut rx = sub.message_rx();
        while let Ok(msg) = rx.recv().await {
            if msg.channel.to_string() != RADAR_RTREE_RELOAD_CHANNEL {
                continue;
            }
            if let Some(raw_id) = msg.value.as_string() {
                if let Ok(place_id) = Uuid::parse_str(raw_id.trim()) {
                    place_l1.invalidate(&place_id).await;
                } else {
                    place_l1.invalidate_all();
                }
            } else {
                place_l1.invalidate_all();
            }
            let cnt = engine.reload_from_db(&pool).await;
            info!(count = cnt, "Hot-reload R*-Tree Beans Radar via Redis Pub/Sub selesai.");
        }
    });
}
