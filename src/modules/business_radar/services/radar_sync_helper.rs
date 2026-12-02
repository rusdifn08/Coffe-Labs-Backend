use fred::interfaces::{KeysInterface, PubsubInterface};
use uuid::Uuid;

use crate::{
    core::{storage::CloudinaryUploadSignature, AppState},
    modules::{
        beans_radar::services::rtree_pubsub_listener::RADAR_RTREE_RELOAD_CHANNEL,
        business_radar::error::BusinessRadarError,
    },
};

const MAX_RADAR_IMAGE_BYTES: usize = 160_000;

pub fn sign_radar_upload(
    state: &AppState,
    owner_user_id: Uuid,
    asset_kind: &str,
    size_bytes: usize,
) -> Result<CloudinaryUploadSignature, BusinessRadarError> {
    if size_bytes == 0 || size_bytes > MAX_RADAR_IMAGE_BYTES {
        return Err(BusinessRadarError::BadRequest(
            "Ukuran gambar WebP melebihi batas maksimal 160 KB.".into(),
        ));
    }
    let suffix = match asset_kind.trim().to_ascii_lowercase().as_str() {
        "logo" => "logo",
        _ => "gallery",
    };
    let folder = format!("coffeelabs/business_radar/{owner_user_id}/{suffix}");
    state
        .cloudinary
        .generate_upload_signature(&folder, None)
        .map_err(|e| BusinessRadarError::Internal(e.to_string()))
}

pub async fn trigger_rtree_hot_reload(state: &AppState, place_id: Option<Uuid>) {
    if let Some(pid) = place_id {
        state.caches.radar_place_l1.invalidate(&pid).await;
    } else {
        state.caches.radar_place_l1.invalidate_all();
    }

    // Reload R*-Tree & broadcast Pub/Sub in background so Save returns in <200ms.
    // Fresh priority listings are already served immediately via `query_active_priority_nearby`.
    let rtree = std::sync::Arc::clone(&state.caches.beans_radar_rtree);
    let pool = state.pool.clone();
    let redis_pool = state.redis.active_pool();
    tokio::spawn(async move {
        let _ = rtree.reload_from_db(&pool).await;
        if let Some(rp) = redis_pool {
            if let Some(pid) = place_id {
                let key = format!("radar:place:{pid}");
                let _ = tokio::time::timeout(
                    std::time::Duration::from_millis(80),
                    rp.next().del::<i64, _>(&key),
                )
                .await;
            }
            let payload = place_id.map(|p| p.to_string()).unwrap_or_else(|| "ALL".to_string());
            let _ = tokio::time::timeout(
                std::time::Duration::from_millis(80),
                rp.next().publish::<i64, _, _>(RADAR_RTREE_RELOAD_CHANNEL, payload),
            )
            .await;
        }
    });
}
