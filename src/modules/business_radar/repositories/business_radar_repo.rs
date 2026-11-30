use sqlx::PgPool;
use uuid::Uuid;

use crate::modules::{
    beans_radar::{models::CoffeeRadarPlaceRow, repositories::radar_place_repo},
    business_radar::{
        dto::ImportableMenuDto,
        error::BusinessRadarError,
        models::{ImportableMenuRow, NearbyClaimDbRow},
    },
};

pub async fn find_owner_listing(
    pool: &PgPool,
    owner_user_id: Uuid,
) -> Result<Option<CoffeeRadarPlaceRow>, BusinessRadarError> {
    let maybe_id = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM coffee_radar_places WHERE owner_business_user_id = $1 AND is_active = TRUE LIMIT 1",
    )
    .bind(owner_user_id)
    .fetch_optional(pool)
    .await?;
    let Some(place_id) = maybe_id else {
        return Ok(None);
    };
    radar_place_repo::fetch_place_by_id(pool, place_id)
        .await
        .map_err(|e| BusinessRadarError::Internal(e.to_string()))
}

pub async fn fetch_claim_candidates_by_ids(
    pool: &PgPool,
    ids: &[Uuid],
) -> Result<Vec<NearbyClaimDbRow>, BusinessRadarError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query_as::<_, NearbyClaimDbRow>(
        r#"SELECT id, name, full_address, city_kabupaten, rating, reviews_count,
                  owner_business_user_id
           FROM coffee_radar_places
           WHERE id = ANY($1) AND is_active = TRUE"#,
    )
    .bind(ids)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn fetch_suggested_menus_for_owner(
    pool: &PgPool,
    owner_user_id: Uuid,
) -> Vec<ImportableMenuDto> {
    let mut out = Vec::new();
    if let Ok(lineups) = sqlx::query_as::<_, ImportableMenuRow>(
        r#"SELECT l.name, l.roast_profile AS category, l.price_idr
           FROM roastery_coffee_lineups l
           JOIN coffee_roasteries r ON r.id = l.roastery_id
           WHERE r.owner_user_id = $1 AND l.is_available = TRUE
           ORDER BY l.display_order ASC
           LIMIT 10"#,
    )
    .bind(owner_user_id)
    .fetch_all(pool)
    .await
    {
        for r in lineups {
            out.push(ImportableMenuDto {
                name: r.name,
                category: r.category,
                price_idr: r.price_idr,
                is_best_seller: true,
            });
        }
    }

    if let Ok(pos_items) = sqlx::query_as::<_, ImportableMenuRow>(
        r#"SELECT m.name, m.category,
                  CASE WHEN m.price_cents > 500000 THEN m.price_cents / 100 ELSE m.price_cents END AS price_idr
           FROM business_menu_items m
           JOIN business_store_configs c ON c.id = m.store_id
           WHERE c.owner_user_id = $1 AND m.is_available = TRUE
           ORDER BY m.display_order ASC
           LIMIT 10"#,
    )
    .bind(owner_user_id)
    .fetch_all(pool)
    .await
    {
        for r in pos_items {
            out.push(ImportableMenuDto {
                name: r.name,
                category: r.category,
                price_idr: r.price_idr,
                is_best_seller: false,
            });
        }
    }
    out.truncate(16);
    out
}

pub async fn toggle_owner_priority(
    pool: &PgPool,
    owner_user_id: Uuid,
    active: bool,
) -> Result<Option<Uuid>, BusinessRadarError> {
    let updated = sqlx::query_scalar::<_, Uuid>(
        "UPDATE coffee_radar_places SET is_business_priority = $2, updated_at = NOW() WHERE owner_business_user_id = $1 AND is_active = TRUE RETURNING id",
    )
    .bind(owner_user_id)
    .bind(active)
    .fetch_optional(pool)
    .await?;
    Ok(updated)
}
