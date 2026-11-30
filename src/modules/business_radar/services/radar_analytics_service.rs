use chrono::Utc;
use fred::interfaces::{HashesInterface, KeysInterface};

use crate::{
    core::AppState,
    modules::business_radar::{
        dto::TrackRadarEventRequest,
        error::BusinessRadarError,
        repositories::business_radar_analytics_repo,
    },
};

const REDIS_ROI_TTL_SECS: i64 = 60 * 60 * 24 * 35;

pub async fn track_event(
    state: &AppState,
    req: TrackRadarEventRequest,
) -> Result<(), BusinessRadarError> {
    let kind = req.event_type.trim().to_ascii_uppercase();
    let valid = matches!(
        kind.as_str(),
        "IMPRESSION" | "DETAIL_CLICK" | "ROUTE_CLICK" | "WA_CLICK"
    );
    if !valid {
        return Err(BusinessRadarError::BadRequest("Tipe event analitik radar tidak valid.".into()));
    }

    if let Some(rp) = state.redis.active_pool() {
        let day = Utc::now().format("%Y-%m-%d");
        let redis_key = format!("radar:roi:{}:{day}", req.place_id);
        let client = rp.next().clone();
        let field = kind.clone();
        tokio::spawn(async move {
            let _ = client.hincrby::<i64, _, _>(&redis_key, &field, 1).await;
            let _ = client.expire::<bool, _>(&redis_key, REDIS_ROI_TTL_SECS).await;
        });
    }

    let pool = state.pool.clone();
    let place_id = req.place_id;
    tokio::spawn(async move {
        let _ = business_radar_analytics_repo::upsert_daily_event(&pool, place_id, &kind).await;
    });

    Ok(())
}
