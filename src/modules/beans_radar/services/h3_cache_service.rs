use std::collections::HashMap;

use fred::prelude::RedisPool;
use h3o::{LatLng, Resolution};
use moka::future::Cache;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    core::error::AppResult,
    modules::beans_radar::{
        models::CoffeeRadarPlaceRow,
        repositories::radar_place_repo,
    },
};

/// Layanan Cache Geospasial Uber H3 + L1 Moka (`AppCaches.radar_place_l1`).
///
/// Arsitektur latensi rendah:
/// - L1 Moka di RAM (~1 µs/lookup, di-invalidate real-time via Redis Pub/Sub `radar:rtree:reload`).
/// - Miss L1 langsung dihidrasi lewat SATU query Postgres PK batch (`WHERE id = ANY($1)` ~15-35 ms).
/// - Tidak pernah melakukan loop N+1 GET/SET ke Redis Cloud WAN agar latensi selalu < 100 ms.
pub struct H3CacheService;

impl H3CacheService {
    /// Menghitung indeks string heksagonal Uber H3 Resolusi 7 untuk kunci sel spasial.
    pub fn cell_res7_string(lat: f64, lng: f64) -> String {
        LatLng::new(lat, lng)
            .map(|c| c.to_cell(Resolution::Seven).to_string())
            .unwrap_or_else(|_| "0".to_string())
    }

    /// Menghidrasi batch ID kedai kopi dari L1 Moka -> Single Batch Postgres PK (`WHERE id = ANY($1)`).
    pub async fn hydrate_ordered_places(
        place_l1: &Cache<Uuid, CoffeeRadarPlaceRow>,
        _redis: Option<RedisPool>,
        pool: &PgPool,
        ids: &[Uuid],
    ) -> AppResult<(Vec<CoffeeRadarPlaceRow>, &'static str)> {
        if ids.is_empty() {
            return Ok((Vec::new(), "EMPTY"));
        }

        let mut map: HashMap<Uuid, CoffeeRadarPlaceRow> = HashMap::with_capacity(ids.len());
        let mut missing_after_l1 = Vec::new();

        for id in ids {
            if let Some(row) = place_l1.get(id).await {
                map.insert(*id, row);
            } else {
                missing_after_l1.push(*id);
            }
        }

        if missing_after_l1.is_empty() {
            return Ok((Self::preserve_order(ids, &map), "L1_RTREE_MOKA"));
        }

        let db_rows = radar_place_repo::batch_hydrate_by_ids(pool, &missing_after_l1).await?;
        for row in db_rows {
            place_l1.insert(row.id, row.clone()).await;
            map.insert(row.id, row);
        }

        Ok((Self::preserve_order(ids, &map), "L1_MOKA_PG_BATCH"))
    }

    fn preserve_order(
        ids: &[Uuid],
        map: &HashMap<Uuid, CoffeeRadarPlaceRow>,
    ) -> Vec<CoffeeRadarPlaceRow> {
        ids.iter().filter_map(|id| map.get(id).cloned()).collect()
    }
}
