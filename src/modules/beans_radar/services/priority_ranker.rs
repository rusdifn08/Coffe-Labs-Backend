use std::collections::HashSet;
use uuid::Uuid;

use crate::modules::beans_radar::{
    category_bitmask::StrictRadarScope,
    dto::RadarPlaceCardDto,
    models::{CoffeeRadarPlaceRow, CompactSpatialNode, PRIORITY_SCOPE_BEANS, PRIORITY_SCOPE_CAFE},
    services::place_filter_rank::sort_cards,
};

#[cfg(test)]
#[path = "priority_ranker_tests.rs"]
mod tests;

pub const MAX_PINNED_PRIORITY_SLOTS: usize = 6;

#[derive(Debug, Clone, Copy)]
pub struct PriorityCandidateMeta {
    pub is_business_priority: bool,
    pub priority_boost_radius_km: f32,
    pub priority_scope_mask: u8,
    pub subscription_valid_until_epoch: i64,
}

impl PriorityCandidateMeta {
    pub fn from_row(row: &CoffeeRadarPlaceRow) -> Self {
        Self {
            is_business_priority: row.is_business_priority,
            priority_boost_radius_km: row.priority_boost_radius_km,
            priority_scope_mask: CompactSpatialNode::build_scope_mask(
                row.enable_cafe_radar_priority,
                row.enable_beans_radar_priority,
            ),
            subscription_valid_until_epoch: row.subscription_valid_until_epoch,
        }
    }
}

pub fn scope_matches_priority_mask(mask: u8, scope: StrictRadarScope) -> bool {
    match scope {
        StrictRadarScope::All => (mask & (PRIORITY_SCOPE_CAFE | PRIORITY_SCOPE_BEANS)) != 0,
        StrictRadarScope::CafeRadar => (mask & PRIORITY_SCOPE_CAFE) != 0,
        StrictRadarScope::BeansRadar => (mask & PRIORITY_SCOPE_BEANS) != 0,
    }
}

pub fn is_priority_eligible(
    meta: PriorityCandidateMeta,
    distance_meters: f64,
    query_radius_km: f64,
    scope: StrictRadarScope,
    now_epoch: i64,
) -> bool {
    if !meta.is_business_priority || now_epoch > meta.subscription_valid_until_epoch {
        return false;
    }
    if !scope_matches_priority_mask(meta.priority_scope_mask, scope) {
        return false;
    }
    let effective_limit_km = query_radius_km.min(f64::from(meta.priority_boost_radius_km.clamp(5.0, 10.0)));
    (distance_meters / 1000.0) <= effective_limit_km
}

pub fn compute_priority_tier_score(
    distance_meters: f64,
    bayesian_score: f32,
    is_open_now: bool,
) -> f64 {
    let dist_km = (distance_meters / 1000.0).max(0.0);
    let open_val = if is_open_now { 1.0 } else { 0.0 };
    0.65 * (-dist_km / 3.0).exp() + 0.25 * (f64::from(bayesian_score) / 5.0) + 0.10 * open_val
}

pub fn partition_and_rank_with_business_priority(
    items: Vec<(RadarPlaceCardDto, PriorityCandidateMeta)>,
    query_radius_km: f64,
    scope: StrictRadarScope,
    sort_mode: Option<&str>,
    now_epoch: i64,
) -> Vec<RadarPlaceCardDto> {
    let mut tier_0: Vec<RadarPlaceCardDto> = Vec::new();
    let mut tier_1: Vec<RadarPlaceCardDto> = Vec::new();

    for (mut card, meta) in items {
        if is_priority_eligible(meta, card.distance_meters, query_radius_km, scope, now_epoch) {
            card.is_business_priority = true;
            if card
                .priority_badge_label
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
            {
                card.priority_badge_label = Some("Rekomendasi".to_string());
            }
            tier_0.push(card);
        } else {
            card.is_business_priority = false;
            card.priority_badge_label = None;
            tier_1.push(card);
        }
    }

    tier_0.sort_by(|a, b| {
        let sa = compute_priority_tier_score(a.distance_meters, a.bayesian_score, a.open_status.is_open_now);
        let sb = compute_priority_tier_score(b.distance_meters, b.bayesian_score, b.open_status.is_open_now);
        sb.total_cmp(&sa)
    });

    if tier_0.len() > MAX_PINNED_PRIORITY_SLOTS {
        for mut overflow in tier_0.drain(MAX_PINNED_PRIORITY_SLOTS..) {
            overflow.is_business_priority = false;
            overflow.priority_badge_label = None;
            tier_1.push(overflow);
        }
    }

    sort_cards(&mut tier_1, sort_mode);

    let mut seen: HashSet<Uuid> = HashSet::with_capacity(tier_0.len() + tier_1.len());
    let mut out = Vec::with_capacity(tier_0.len() + tier_1.len());
    for card in tier_0.into_iter().chain(tier_1.into_iter()) {
        if seen.insert(card.id) {
            out.push(card);
        }
    }
    out
}
