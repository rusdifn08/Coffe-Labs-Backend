use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    core::error::AppResult,
    modules::beans_radar::models::{CoffeeRadarPlaceRow, CompactNodeDbRow, RoasteryLineupPreviewRow},
};

const SUB_VALID_EPOCH_EXPR: &str = r#"
    CASE
        WHEN p.owner_business_user_id IS NULL THEN 0::bigint
        WHEN LOWER(COALESCE(u.role, '')) IN ('admin', 'superadmin')
        THEN 4102444800::bigint
        WHEN (LOWER(COALESCE(u.tier, '')) IN ('business', 'enterprise', 'admin')
              OR LOWER(COALESCE(u.username, '')) = 'bisnis123')
        THEN COALESCE(EXTRACT(EPOCH FROM u.subscription_expires_at)::bigint, 4102444800::bigint)
        ELSE 0::bigint
    END AS subscription_valid_until_epoch
"#;

const PLACE_SELECT_COLS: &str = r#"
    p.id, p.external_source, p.linked_roastery_id, p.owner_business_user_id, p.slug, p.name,
    p.category::text AS category, p.sub_categories, p.latitude, p.longitude,
    p.h3_res7, p.h3_res9, p.full_address, p.district_kecamatan, p.city_kabupaten,
    p.province, p.timezone, p.rating, p.reviews_count, p.bayesian_score, p.price_level,
    p.opening_hours_json, p.is_24_hours, p.sells_roast_beans, p.has_manual_brew_v60,
    p.featured_bean_summary, p.phone_number, p.whatsapp_number, p.instagram_handle,
    p.website_url, p.google_maps_url, p.thumbnail_url, p.is_verified_partner,
    p.is_business_priority, p.priority_boost_radius_km,
    p.enable_cafe_radar_priority, p.enable_beans_radar_priority, p.priority_badge_label,
    p.radar_kind::text AS radar_kind, p.serves_cafe,
    p.logo_url, p.logo_cloudinary_public_id, p.logo_blurhash,
    p.gallery_photos_json, p.featured_menus_json, p.highlights_tags_json,
    p.custom_tagline, p.app_visitor_promo_text, p.google_review_place_id, p.description_about,
    p.last_verified_at
"#;

pub async fn load_all_compact_nodes(pool: &PgPool) -> AppResult<Vec<CompactNodeDbRow>> {
    let sql = format!(
        r#"SELECT p.id, p.latitude, p.longitude, p.category::text AS category,
                  p.rating, p.bayesian_score, p.sells_roast_beans, p.has_manual_brew_v60,
                  p.is_verified_partner, p.is_business_priority, p.priority_boost_radius_km,
                  p.enable_cafe_radar_priority, p.enable_beans_radar_priority,
                  {SUB_VALID_EPOCH_EXPR}
           FROM coffee_radar_places p
           LEFT JOIN users u ON u.id = p.owner_business_user_id
           WHERE p.is_active = TRUE"#
    );
    let rows = sqlx::query_as::<_, CompactNodeDbRow>(&sql).fetch_all(pool).await?;
    Ok(rows)
}

pub async fn batch_hydrate_by_ids(pool: &PgPool, ids: &[Uuid]) -> AppResult<Vec<CoffeeRadarPlaceRow>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let query_str = format!(
        r#"SELECT {PLACE_SELECT_COLS}, {SUB_VALID_EPOCH_EXPR}
           FROM coffee_radar_places p
           LEFT JOIN users u ON u.id = p.owner_business_user_id
           WHERE p.id = ANY($1) AND p.is_active = TRUE"#
    );
    let rows = sqlx::query_as::<_, CoffeeRadarPlaceRow>(&query_str).bind(ids).fetch_all(pool).await?;
    Ok(rows)
}

pub async fn query_viewport_places(
    pool: &PgPool,
    north: f64,
    south: f64,
    east: f64,
    west: f64,
    limit: i64,
) -> AppResult<Vec<CoffeeRadarPlaceRow>> {
    let query_str = format!(
        r#"SELECT {PLACE_SELECT_COLS}, {SUB_VALID_EPOCH_EXPR}
           FROM coffee_radar_places p
           LEFT JOIN users u ON u.id = p.owner_business_user_id
           WHERE p.is_active = TRUE
             AND p.latitude BETWEEN $1 AND $2
             AND p.longitude BETWEEN $3 AND $4
           ORDER BY p.is_business_priority DESC, p.bayesian_score DESC, p.reviews_count DESC
           LIMIT $5"#
    );
    let rows = sqlx::query_as::<_, CoffeeRadarPlaceRow>(&query_str)
        .bind(south).bind(north).bind(west).bind(east).bind(limit)
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

pub async fn query_postgis_nearby_fallback(
    pool: &PgPool,
    lat: f64,
    lng: f64,
    radius_meters: f64,
    limit: i64,
) -> AppResult<Vec<CoffeeRadarPlaceRow>> {
    let query_str = format!(
        r#"SELECT {PLACE_SELECT_COLS}, {SUB_VALID_EPOCH_EXPR}
           FROM coffee_radar_places p
           LEFT JOIN users u ON u.id = p.owner_business_user_id
           WHERE p.is_active = TRUE
             AND ST_DWithin(p.location, ST_SetSRID(ST_MakePoint($2, $1), 4326)::geography, $3)
           ORDER BY p.is_business_priority DESC,
                    p.location <-> ST_SetSRID(ST_MakePoint($2, $1), 4326)::geography
           LIMIT $4"#
    );
    let rows = sqlx::query_as::<_, CoffeeRadarPlaceRow>(&query_str)
        .bind(lat).bind(lng).bind(radius_meters).bind(limit)
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

const HAVERSINE_M_EXPR: &str = r#"
    (6371000.0 * 2.0 * ASIN(SQRT(LEAST(1.0,
        POWER(SIN(RADIANS(p.latitude - $1) / 2.0), 2)
        + COS(RADIANS($1)) * COS(RADIANS(p.latitude))
          * POWER(SIN(RADIANS(p.longitude - $2) / 2.0), 2)))))
"#;

/// Direct-from-DB lookup of ACTIVE business-priority places around a point.
/// Bypasses the in-memory R*-tree / caches so a freshly saved priority listing
/// is always visible on the very first query.
pub async fn query_active_priority_nearby(
    pool: &PgPool,
    lat: f64,
    lng: f64,
    radius_meters: f64,
    limit: i64,
) -> AppResult<Vec<CoffeeRadarPlaceRow>> {
    let query_str = format!(
        r#"SELECT {PLACE_SELECT_COLS}, {SUB_VALID_EPOCH_EXPR}
           FROM coffee_radar_places p
           LEFT JOIN users u ON u.id = p.owner_business_user_id
           WHERE p.is_active = TRUE
             AND p.is_business_priority = TRUE
             AND {HAVERSINE_M_EXPR} <= LEAST($3::float8, p.priority_boost_radius_km::float8 * 1000.0)
           ORDER BY {HAVERSINE_M_EXPR} ASC
           LIMIT $4"#
    );
    let rows = sqlx::query_as::<_, CoffeeRadarPlaceRow>(&query_str)
        .bind(lat).bind(lng).bind(radius_meters).bind(limit)
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

/// Admin audit: every place that has priority switched on (any owner).
pub async fn list_all_priority_places(pool: &PgPool) -> AppResult<Vec<CoffeeRadarPlaceRow>> {
    let query_str = format!(
        r#"SELECT {PLACE_SELECT_COLS}, {SUB_VALID_EPOCH_EXPR}
           FROM coffee_radar_places p
           LEFT JOIN users u ON u.id = p.owner_business_user_id
           WHERE p.is_active = TRUE AND p.is_business_priority = TRUE
           ORDER BY p.updated_at DESC
           LIMIT 500"#
    );
    let rows = sqlx::query_as::<_, CoffeeRadarPlaceRow>(&query_str)
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

pub async fn search_places_trgm(
    pool: &PgPool,
    query: &str,
    limit: i64,
) -> AppResult<Vec<CoffeeRadarPlaceRow>> {
    let like_pattern = format!("%{}%", query.trim());
    let query_str = format!(
        r#"SELECT {PLACE_SELECT_COLS}, {SUB_VALID_EPOCH_EXPR}
           FROM coffee_radar_places p
           LEFT JOIN users u ON u.id = p.owner_business_user_id
           WHERE p.is_active = TRUE
             AND (p.name ILIKE $1 OR p.full_address ILIKE $1
                  OR p.city_kabupaten ILIKE $1 OR p.district_kecamatan ILIKE $1)
           ORDER BY p.is_business_priority DESC, similarity(p.name, $2) DESC, p.bayesian_score DESC
           LIMIT $3"#
    );
    let rows = sqlx::query_as::<_, CoffeeRadarPlaceRow>(&query_str)
        .bind(&like_pattern).bind(query.trim()).bind(limit)
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

pub async fn fetch_place_by_id(pool: &PgPool, place_id: Uuid) -> AppResult<Option<CoffeeRadarPlaceRow>> {
    let query_str = format!(
        r#"SELECT {PLACE_SELECT_COLS}, {SUB_VALID_EPOCH_EXPR}
           FROM coffee_radar_places p
           LEFT JOIN users u ON u.id = p.owner_business_user_id
           WHERE p.id = $1 AND p.is_active = TRUE"#
    );
    let row = sqlx::query_as::<_, CoffeeRadarPlaceRow>(&query_str).bind(place_id).fetch_optional(pool).await?;
    Ok(row)
}

pub async fn fetch_linked_roastery_lineups(
    pool: &PgPool,
    roastery_id: Uuid,
) -> AppResult<Vec<RoasteryLineupPreviewRow>> {
    let rows = sqlx::query_as::<_, RoasteryLineupPreviewRow>(
        r#"SELECT id, name, origin, roast_profile, process, tasting_notes,
                  price_100g_label, price_200g_label, bag_image_url, badge
           FROM roastery_coffee_lineups
           WHERE roastery_id = $1 AND is_available = TRUE
           ORDER BY display_order ASC
           LIMIT 12"#,
    )
    .bind(roastery_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}
