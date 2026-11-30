use rstar::{PointDistance, RTreeObject, AABB};
use sqlx::FromRow;
use uuid::Uuid;

use crate::modules::beans_radar::{
    category_bitmask::compute_effective_category_flags,
    spatial_math::to_unit_sphere,
};

pub const PRIORITY_SCOPE_CAFE: u8 = 1 << 0;
pub const PRIORITY_SCOPE_BEANS: u8 = 1 << 1;

/// Node ringan (~72 byte) pada L1 In-Memory R*-Tree + Business Priority Metadata.
#[derive(Debug, Clone)]
pub struct CompactSpatialNode {
    pub place_id: Uuid,
    pub point_3d: [f64; 3],
    pub latitude: f64,
    pub longitude: f64,
    #[allow(dead_code)]
    pub category_code: u8,
    pub category_flags: u16,
    pub rating_x10: u8,
    #[allow(dead_code)]
    pub bayesian_x1000: u16,
    pub sells_roast_beans: bool,
    #[allow(dead_code)]
    pub is_verified_partner: bool,
    pub is_business_priority: bool,
    pub priority_radius_meters: u16,
    #[allow(dead_code)]
    pub priority_scope_mask: u8,
    pub subscription_valid_until_epoch: i64,
}

impl CompactSpatialNode {
    pub fn category_to_code(cat: &str) -> u8 {
        match cat.trim().to_uppercase().as_str() {
            "ROASTERY" => 1,
            "SPECIALTY_CAFE" => 2,
            "COFFEE_SHOP" => 3,
            "BEAN_SELLER" => 4,
            "CAFE_RESTO" => 5,
            _ => 3,
        }
    }

    pub fn build_scope_mask(enable_cafe: bool, enable_beans: bool) -> u8 {
        let mut mask = 0u8;
        if enable_cafe {
            mask |= PRIORITY_SCOPE_CAFE;
        }
        if enable_beans {
            mask |= PRIORITY_SCOPE_BEANS;
        }
        mask
    }

    pub fn from_compact_row(row: &CompactNodeDbRow) -> Self {
        let code = Self::category_to_code(&row.category);
        let flags = compute_effective_category_flags(
            &row.category,
            row.sells_roast_beans,
            row.has_manual_brew_v60,
            row.is_business_priority,
            row.enable_cafe_radar_priority,
            row.enable_beans_radar_priority,
        );
        let scope_mask = Self::build_scope_mask(
            row.enable_cafe_radar_priority,
            row.enable_beans_radar_priority,
        );
        let radius_m = (row.priority_boost_radius_km.clamp(5.0, 10.0) * 1000.0).round() as u16;
        Self {
            place_id: row.id,
            point_3d: to_unit_sphere(row.latitude, row.longitude),
            latitude: row.latitude,
            longitude: row.longitude,
            category_code: code,
            category_flags: flags,
            rating_x10: ((row.rating * 10.0).round().clamp(0.0, 50.0)) as u8,
            bayesian_x1000: ((row.bayesian_score * 1000.0).round().clamp(0.0, 5000.0)) as u16,
            sells_roast_beans: row.sells_roast_beans
                || (row.is_business_priority && row.enable_beans_radar_priority),
            is_verified_partner: row.is_verified_partner,
            is_business_priority: row.is_business_priority,
            priority_radius_meters: radius_m,
            priority_scope_mask: scope_mask,
            subscription_valid_until_epoch: row.subscription_valid_until_epoch,
        }
    }
}

impl RTreeObject for CompactSpatialNode {
    type Envelope = AABB<[f64; 3]>;

    fn envelope(&self) -> Self::Envelope {
        AABB::from_point(self.point_3d)
    }
}

impl PointDistance for CompactSpatialNode {
    fn distance_2(&self, point: &[f64; 3]) -> f64 {
        let dx = self.point_3d[0] - point[0];
        let dy = self.point_3d[1] - point[1];
        let dz = self.point_3d[2] - point[2];
        dx * dx + dy * dy + dz * dz
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct CompactNodeDbRow {
    pub id: Uuid,
    pub latitude: f64,
    pub longitude: f64,
    pub category: String,
    pub rating: f32,
    pub bayesian_score: f32,
    pub sells_roast_beans: bool,
    pub has_manual_brew_v60: bool,
    pub is_verified_partner: bool,
    pub is_business_priority: bool,
    pub priority_boost_radius_km: f32,
    pub enable_cafe_radar_priority: bool,
    pub enable_beans_radar_priority: bool,
    pub subscription_valid_until_epoch: i64,
}
