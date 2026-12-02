use uuid::Uuid;

use super::{partition_and_rank_with_business_priority, PriorityCandidateMeta};
use crate::modules::beans_radar::{
    category_bitmask::{compute_effective_category_flags, matches_strict_filter, StrictCategoryFilter, StrictRadarScope},
    dto::{OpenStatusDto, RadarPlaceCardDto},
    models::PRIORITY_SCOPE_CAFE,
};

fn mk_card(id: Uuid, dist_km: f64) -> RadarPlaceCardDto {
    RadarPlaceCardDto {
        id, slug: "s".into(), linked_roastery_id: None, name: "Cafe".into(),
        category: "SPECIALTY_CAFE".into(), sub_categories: vec![],
        latitude: -6.9, longitude: 107.6, h3_res7: "0".into(),
        full_address: String::new(), district_kecamatan: String::new(),
        city_kabupaten: "Bandung".into(), province: "Jawa Barat".into(),
        rating: 4.8, reviews_count: 100, bayesian_score: 4.75, price_level: 2,
        distance_meters: dist_km * 1000.0, distance_label: String::new(),
        walk_eta_min: None, ride_eta_min: 5,
        open_status: OpenStatusDto {
            is_open_now: true, is_closing_soon: false,
            status_label_id: "Buka".into(), timezone_abbr: "WIB".into(),
        },
        sells_roast_beans: false, has_manual_brew_v60: true, featured_bean_summary: None,
        google_maps_url: None, thumbnail_url: None, is_verified_partner: true,
        is_business_priority: false, priority_badge_label: Some("Rekomendasi".into()),
        priority_boost_radius_km: Some(7.0),
        radar_kind: "CAFE".into(), serves_cafe: true,
        enable_cafe_radar_priority: true, enable_beans_radar_priority: false,
        logo_url: None, custom_tagline: None,
        app_visitor_promo_text: None, highlights_tags: vec![], featured_menus: vec![],
    }
}

#[test]
fn assertion_1_inside_boost_radius_ranks_above_closer_organic_no_duplicates() {
    let biz_id = Uuid::now_v7();
    let org_id = Uuid::now_v7();
    let items = vec![
        (mk_card(org_id, 0.5), PriorityCandidateMeta {
            is_business_priority: false, priority_boost_radius_km: 7.0,
            priority_scope_mask: PRIORITY_SCOPE_CAFE, subscription_valid_until_epoch: 0,
        }),
        (mk_card(biz_id, 3.5), PriorityCandidateMeta {
            is_business_priority: true, priority_boost_radius_km: 7.0,
            priority_scope_mask: PRIORITY_SCOPE_CAFE, subscription_valid_until_epoch: 2_000,
        }),
        (mk_card(biz_id, 3.5), PriorityCandidateMeta {
            is_business_priority: true, priority_boost_radius_km: 7.0,
            priority_scope_mask: PRIORITY_SCOPE_CAFE, subscription_valid_until_epoch: 2_000,
        }),
    ];
    let ranked = partition_and_rank_with_business_priority(items, 10.0, StrictRadarScope::CafeRadar, Some("nearest"), 1_000);
    assert_eq!(ranked.len(), 2);
    assert_eq!(ranked[0].id, biz_id);
    assert!(ranked[0].is_business_priority);
    assert_eq!(ranked[1].id, org_id);
    assert!(!ranked[1].is_business_priority);
}

#[test]
fn assertion_2_outside_boost_radius_does_not_override_organic() {
    let far_biz = Uuid::now_v7();
    let near_org = Uuid::now_v7();
    let items = vec![
        (mk_card(far_biz, 14.0), PriorityCandidateMeta {
            is_business_priority: true, priority_boost_radius_km: 10.0,
            priority_scope_mask: PRIORITY_SCOPE_CAFE, subscription_valid_until_epoch: 2_000,
        }),
        (mk_card(near_org, 0.5), PriorityCandidateMeta {
            is_business_priority: false, priority_boost_radius_km: 7.0,
            priority_scope_mask: PRIORITY_SCOPE_CAFE, subscription_valid_until_epoch: 0,
        }),
    ];
    let ranked = partition_and_rank_with_business_priority(items, 20.0, StrictRadarScope::CafeRadar, Some("nearest"), 1_000);
    assert_eq!(ranked[0].id, near_org);
    assert!(!ranked[1].is_business_priority);
}

#[test]
fn assertion_3_expired_subscription_auto_demotes_to_organic() {
    let exp_biz = Uuid::now_v7();
    let items = vec![(mk_card(exp_biz, 2.0), PriorityCandidateMeta {
        is_business_priority: true, priority_boost_radius_km: 8.0,
        priority_scope_mask: PRIORITY_SCOPE_CAFE, subscription_valid_until_epoch: 900,
    })];
    let ranked = partition_and_rank_with_business_priority(items, 10.0, StrictRadarScope::CafeRadar, Some("nearest"), 1_000);
    assert!(!ranked[0].is_business_priority);
    assert!(ranked[0].priority_badge_label.is_none());
}

#[test]
fn assertion_4_strict_filter_isolation_cafe_only_never_leaks_to_beans() {
    let flags = compute_effective_category_flags("ROASTERY", true, true, true, true, false);
    assert!(matches_strict_filter(flags, StrictRadarScope::CafeRadar, StrictCategoryFilter::All));
    assert!(!matches_strict_filter(flags, StrictRadarScope::BeansRadar, StrictCategoryFilter::All));
}
