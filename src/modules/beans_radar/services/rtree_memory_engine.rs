use std::sync::{
    atomic::{AtomicI64, AtomicUsize, Ordering},
    Arc,
};
use arc_swap::ArcSwap;
use chrono::Utc;
use rstar::RTree;
use sqlx::PgPool;
use tracing::{info, warn};
use uuid::Uuid;

use crate::modules::beans_radar::{
    category_bitmask::{matches_strict_filter, StrictCategoryFilter, StrictRadarScope},
    models::CompactSpatialNode,
    repositories::{favorite_place_repo, radar_place_repo},
    spatial_math::{chord_dist_sq_for_meters, haversine_meters, to_unit_sphere},
};

#[derive(Debug, Clone)]
pub struct RTreeCandidate {
    pub place_id: Uuid,
    pub distance_meters: f64,
}

#[derive(Debug, Clone)]
pub struct RTreeQueryFilter {
    pub scope: StrictRadarScope,
    pub strict_category: StrictCategoryFilter,
    pub min_rating_x10: u8,
    pub sells_beans_only: bool,
}

pub struct RTreeMemoryEngine {
    tree: ArcSwap<RTree<CompactSpatialNode>>,
    node_count: AtomicUsize,
    last_refresh_epoch: AtomicI64,
}

impl RTreeMemoryEngine {
    pub fn empty() -> Arc<Self> {
        Arc::new(Self {
            tree: ArcSwap::from_pointee(RTree::new()),
            node_count: AtomicUsize::new(0),
            last_refresh_epoch: AtomicI64::new(0),
        })
    }

    pub fn loaded_nodes_count(&self) -> usize {
        self.node_count.load(Ordering::Relaxed)
    }

    pub async fn reload_from_db(&self, pool: &PgPool) -> usize {
        let _ = favorite_place_repo::sync_published_business_roasteries(pool).await;
        match radar_place_repo::load_all_compact_nodes(pool).await {
            Ok(rows) => {
                let nodes: Vec<CompactSpatialNode> = rows.iter().map(CompactSpatialNode::from_compact_row).collect();
                let count = nodes.len();
                self.tree.store(Arc::new(RTree::bulk_load(nodes)));
                self.node_count.store(count, Ordering::Relaxed);
                self.last_refresh_epoch.store(Utc::now().timestamp(), Ordering::Relaxed);
                info!(count, "🗺️ Beans Radar L1 R*-Tree dimuat ulang.");
                count
            }
            Err(err) => {
                warn!(error = %err, "Gagal memuat ulang R*-Tree Beans Radar.");
                self.loaded_nodes_count()
            }
        }
    }

    pub fn spawn_background_refresher(engine: Arc<Self>, pool: PgPool) {
        tokio::spawn(async move {
            engine.reload_from_db(&pool).await;
            let mut ticker = tokio::time::interval(std::time::Duration::from_secs(300));
            ticker.tick().await;
            loop {
                ticker.tick().await;
                engine.reload_from_db(&pool).await;
            }
        });
    }

    pub fn locate_within_radius(
        &self,
        lat: f64,
        lng: f64,
        radius_km: f64,
        filter: &RTreeQueryFilter,
        max_candidates: usize,
    ) -> Vec<RTreeCandidate> {
        let guard = self.tree.load();
        if guard.size() == 0 {
            return Vec::new();
        }
        let now_epoch = Utc::now().timestamp();
        let query_pt = to_unit_sphere(lat, lng);
        let max_chord_sq = chord_dist_sq_for_meters(radius_km * 1000.0);
        let mut priority_hits = Vec::new();
        let mut organic_hits = Vec::new();

        for node in guard.locate_within_distance(query_pt, max_chord_sq) {
            if !Self::matches_filter(node, filter) {
                continue;
            }
            let dist_m = haversine_meters(lat, lng, node.latitude, node.longitude);
            let active_boost = node.is_business_priority
                && now_epoch <= node.subscription_valid_until_epoch
                && dist_m <= f64::from(node.priority_radius_meters);
            let cand = RTreeCandidate { place_id: node.place_id, distance_meters: dist_m };
            if active_boost { priority_hits.push(cand); } else { organic_hits.push(cand); }
        }

        priority_hits.sort_by(|a, b| a.distance_meters.total_cmp(&b.distance_meters));
        organic_hits.sort_by(|a, b| a.distance_meters.total_cmp(&b.distance_meters));
        organic_hits.truncate(max_candidates.saturating_sub(priority_hits.len()));
        priority_hits.extend(organic_hits);
        priority_hits
    }

    pub fn knn_nearest(&self, lat: f64, lng: f64, filter: &RTreeQueryFilter, k: usize) -> Vec<RTreeCandidate> {
        let guard = self.tree.load();
        if guard.size() == 0 {
            return Vec::new();
        }
        guard
            .nearest_neighbor_iter(to_unit_sphere(lat, lng))
            .filter(|n| Self::matches_filter(n, filter))
            .take(k)
            .map(|n| RTreeCandidate { place_id: n.place_id, distance_meters: haversine_meters(lat, lng, n.latitude, n.longitude) })
            .collect()
    }

    pub fn nearest_place_id_within_radius(&self, lat: f64, lng: f64, max_meters: f64) -> Option<(Uuid, f64)> {
        let guard = self.tree.load();
        if guard.size() == 0 {
            return None;
        }
        let node = guard.nearest_neighbor(to_unit_sphere(lat, lng))?;
        let dist = haversine_meters(lat, lng, node.latitude, node.longitude);
        (dist <= max_meters).then_some((node.place_id, dist))
    }

    pub fn find_nearby_claim_candidates(&self, lat: f64, lng: f64, max_meters: f64) -> Vec<(Uuid, f64)> {
        let guard = self.tree.load();
        if guard.size() == 0 {
            return Vec::new();
        }
        let mut out: Vec<(Uuid, f64)> = guard
            .locate_within_distance(to_unit_sphere(lat, lng), chord_dist_sq_for_meters(max_meters))
            .map(|n| (n.place_id, haversine_meters(lat, lng, n.latitude, n.longitude)))
            .filter(|(_, d)| *d <= max_meters)
            .collect();
        out.sort_by(|a, b| a.1.total_cmp(&b.1));
        out.truncate(8);
        out
    }

    fn matches_filter(node: &CompactSpatialNode, filter: &RTreeQueryFilter) -> bool {
        if !matches_strict_filter(node.category_flags, filter.scope, filter.strict_category) {
            return false;
        }
        if node.rating_x10 < filter.min_rating_x10 {
            return false;
        }
        !filter.sells_beans_only || node.sells_roast_beans
    }
}
