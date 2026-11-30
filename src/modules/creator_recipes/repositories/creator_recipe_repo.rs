use serde_json::Value;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

pub use crate::modules::creator_recipes::repositories::creator_recipe_row_mapper::CreatorWorldRecipeRow;
use crate::modules::creator_recipes::repositories::creator_recipe_row_mapper::map_creator_recipe_row;

const SELECT_WORLD_RECIPES_BASE: &str = r#"
SELECT r.id, r.recipe_slug, r.recipe_version, r.title, r.subtitle_tagline,
       r.method_id, r.method_display_name, r.archetype,
       r.coffee_dose_g, r.water_total_ml, r.ice_grams, r.brew_ratio,
       r.primary_temp_c, r.secondary_temp_c, r.target_grind_microns,
       r.grind_label, r.target_duration_sec, r.pour_steps_json,
       r.recommended_roast_levels, r.recommended_processes, r.flavor_profile_notes,
       r.creator_story_notes, r.publication_status::text AS publication_status,
       r.is_creator_brew_verified, r.verified_brews_count, r.ratings_count,
       r.avg_taste_rating, r.wilson_promotion_score,
       r.creator_user_id, u.username AS creator_username,
       COALESCE(p.display_name, u.full_name, u.username) AS creator_display_name,
       u.tier AS creator_raw_tier, u.role AS creator_role, u.subscription_expires_at AS creator_sub_exp,
       p.custom_barista_title, COALESCE(p.custom_title_icon, 'sparkles') AS custom_title_icon,
       p.custom_title_color_hex, COALESCE(p.profile_theme::text, 'STANDARD_CREAM') AS profile_theme,
       COALESCE(p.avatar_url, u.avatar_url) AS avatar_url, p.banner_url,
       COALESCE(p.bio, '') AS bio,
       COALESCE(p.social_links_json, '{}'::jsonb) AS social_links_json,
       COALESCE(p.showcase_gear_json, '[]'::jsonb) AS showcase_gear_json,
       COALESCE(p.show_gear_on_profile, TRUE) AS show_gear_on_profile,
       COALESCE(p.creator_total_world_recipes, 0) AS creator_total_world_recipes,
       COALESCE(p.creator_total_recipe_brews, 0) AS creator_total_recipe_brews
FROM creator_world_recipes r
INNER JOIN users u ON u.id = r.creator_user_id
LEFT JOIN user_profile_projections p ON p.user_id = r.creator_user_id
"#;

pub async fn list_world_recipes(
    pool: &PgPool,
    source: &str,
    method_id: Option<&str>,
    search: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<CreatorWorldRecipeRow>, sqlx::Error> {
    let q = format!(
        "{SELECT_WORLD_RECIPES_BASE}
         WHERE r.publication_status IN ('WORLD_COMMUNITY_PUBLISHED', 'WORLD_FEATURED_SPOTLIGHT')
           AND ($1 = 'ALL' OR ($1 = 'PRO_CREATORS' AND r.creator_tier_snapshot = 'Pro') OR ($1 = 'BUSINESS_ROASTERIES' AND r.creator_tier_snapshot = 'Business'))
           AND ($2::text IS NULL OR r.method_id = $2)
           AND ($3::text IS NULL OR r.title ILIKE '%' || $3 || '%')
         ORDER BY r.wilson_promotion_score DESC, r.verified_brews_count DESC, r.created_at DESC
         LIMIT $4 OFFSET $5"
    );
    let rows = sqlx::query(&q)
        .bind(source)
        .bind(method_id)
        .bind(search)
        .bind(limit.clamp(1, 100))
        .bind(offset.max(0))
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().map(map_creator_recipe_row).collect())
}

pub async fn list_creator_recipes(
    pool: &PgPool,
    creator_id: Uuid,
) -> Result<Vec<CreatorWorldRecipeRow>, sqlx::Error> {
    let q = format!(
        "{SELECT_WORLD_RECIPES_BASE}
         WHERE r.creator_user_id = $1 AND r.publication_status <> 'ARCHIVED'
         ORDER BY r.created_at DESC LIMIT 80"
    );
    let rows = sqlx::query(&q).bind(creator_id).fetch_all(pool).await?;
    Ok(rows.iter().map(map_creator_recipe_row).collect())
}

pub async fn find_world_recipe_by_id(
    pool: &PgPool,
    recipe_id: Uuid,
) -> Result<Option<CreatorWorldRecipeRow>, sqlx::Error> {
    let q = format!("{SELECT_WORLD_RECIPES_BASE} WHERE r.id = $1");
    let row = sqlx::query(&q).bind(recipe_id).fetch_optional(pool).await?;
    Ok(row.as_ref().map(map_creator_recipe_row))
}

pub async fn insert_recipe_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    recipe_id: Uuid,
    creator_id: Uuid,
    tier_label: &str,
    slug: &str,
    req: &crate::modules::creator_recipes::dto::PublishCreatorRecipeDto,
    ratio: f32,
    status_str: &str,
    linked_thread_id: Option<Uuid>,
) -> Result<(), sqlx::Error> {
    let steps_val = serde_json::to_value(&req.pour_steps).unwrap_or(Value::Array(Vec::new()));
    let roasts_val = serde_json::to_value(&req.recommended_roast_levels).unwrap_or(Value::Array(Vec::new()));
    let proc_val = serde_json::to_value(&req.recommended_processes).unwrap_or(Value::Array(Vec::new()));
    let notes_val = serde_json::to_value(&req.flavor_profile_notes).unwrap_or(Value::Array(Vec::new()));

    sqlx::query(
        r#"
        INSERT INTO creator_world_recipes (
            id, creator_user_id, creator_tier_snapshot, recipe_slug, title, subtitle_tagline,
            method_id, method_display_name, archetype, coffee_dose_g, water_total_ml, ice_grams,
            brew_ratio, primary_temp_c, secondary_temp_c, target_grind_microns, grind_label,
            target_duration_sec, pour_steps_json, recommended_roast_levels, recommended_processes,
            flavor_profile_notes, creator_story_notes, publication_status, linked_social_thread_id
        ) VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17,
            $18, $19, $20, $21, $22, $23, $24::creator_recipe_publication_status, $25
        )
        "#,
    )
    .bind(recipe_id)
    .bind(creator_id)
    .bind(tier_label)
    .bind(slug)
    .bind(req.title.trim())
    .bind(req.subtitle_tagline.trim())
    .bind(req.method_id.trim())
    .bind(req.method_display_name.trim())
    .bind(req.archetype.trim().to_ascii_uppercase())
    .bind(req.coffee_dose_g)
    .bind(req.water_total_ml)
    .bind(req.ice_grams.max(0.0))
    .bind(ratio)
    .bind(req.primary_temp_c)
    .bind(req.secondary_temp_c)
    .bind(req.target_grind_microns.clamp(150, 1800))
    .bind(req.grind_label.trim())
    .bind(req.target_duration_sec)
    .bind(steps_val)
    .bind(roasts_val)
    .bind(proc_val)
    .bind(notes_val)
    .bind(req.creator_story_notes.trim())
    .bind(status_str)
    .bind(linked_thread_id)
    .execute(&mut **tx)
    .await?;

    sqlx::query(
        r#"
        UPDATE user_profile_projections
        SET creator_total_world_recipes = creator_total_world_recipes + 1,
            total_recipes_created_count = total_recipes_created_count + 1,
            updated_at = NOW()
        WHERE user_id = $1
        "#,
    )
    .bind(creator_id)
    .execute(&mut **tx)
    .await?;

    Ok(())
}
