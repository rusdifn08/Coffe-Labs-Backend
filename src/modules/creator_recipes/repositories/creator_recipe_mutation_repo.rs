use serde_json::Value;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::modules::creator_recipes::{
    dto::PublishCreatorRecipeDto, error::CreatorRecipeError,
    wilson_ranker::compute_wilson_promotion_score,
};

pub async fn update_creator_recipe(
    pool: &PgPool,
    recipe_id: Uuid,
    user_id: Uuid,
    req: &PublishCreatorRecipeDto,
    ratio: f32,
) -> Result<(), CreatorRecipeError> {
    let steps_val = serde_json::to_value(&req.pour_steps).unwrap_or(Value::Array(Vec::new()));
    let notes_val = serde_json::to_value(&req.flavor_profile_notes).unwrap_or(Value::Array(Vec::new()));
    let row = sqlx::query(
        r#"
        UPDATE creator_world_recipes
        SET title = $3, subtitle_tagline = $4, coffee_dose_g = $5, water_total_ml = $6,
            brew_ratio = $7, primary_temp_c = $8, target_grind_microns = $9, grind_label = $10,
            target_duration_sec = $11, pour_steps_json = $12, flavor_profile_notes = $13,
            creator_story_notes = $14, recipe_version = recipe_version + 1, updated_at = NOW()
        WHERE id = $1 AND creator_user_id = $2
        RETURNING id
        "#,
    )
    .bind(recipe_id)
    .bind(user_id)
    .bind(req.title.trim())
    .bind(req.subtitle_tagline.trim())
    .bind(req.coffee_dose_g)
    .bind(req.water_total_ml)
    .bind(ratio)
    .bind(req.primary_temp_c)
    .bind(req.target_grind_microns.clamp(150, 1800))
    .bind(req.grind_label.trim())
    .bind(req.target_duration_sec)
    .bind(steps_val)
    .bind(notes_val)
    .bind(req.creator_story_notes.trim())
    .fetch_optional(pool)
    .await?;

    if row.is_none() {
        return Err(CreatorRecipeError::Forbidden);
    }
    Ok(())
}

pub async fn archive_creator_recipe(
    pool: &PgPool,
    recipe_id: Uuid,
    user_id: Uuid,
) -> Result<(), CreatorRecipeError> {
    let row = sqlx::query(
        r#"
        UPDATE creator_world_recipes
        SET publication_status = 'ARCHIVED'::creator_recipe_publication_status, updated_at = NOW()
        WHERE id = $1 AND creator_user_id = $2
        RETURNING id
        "#,
    )
    .bind(recipe_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    if row.is_none() {
        return Err(CreatorRecipeError::Forbidden);
    }
    Ok(())
}

pub async fn rate_verified_recipe(
    pool: &PgPool,
    recipe_id: Uuid,
    user_id: Uuid,
    stars: i16,
    comment: Option<&str>,
) -> Result<(), CreatorRecipeError> {
    let has_brew = sqlx::query(
        r#"
        SELECT 1 FROM brew_verification_sessions
        WHERE user_id = $1 AND recipe_id = $2 AND status = 'VERIFIED_COMPLETED'
        LIMIT 1
        "#,
    )
    .bind(user_id)
    .bind(recipe_id.to_string())
    .fetch_optional(pool)
    .await?;
    if has_brew.is_none() {
        return Err(CreatorRecipeError::BrewProofRequired);
    }

    sqlx::query(
        r#"
        INSERT INTO creator_recipe_verified_ratings (recipe_id, user_id, rating_stars, tasting_comment)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (recipe_id, user_id) DO UPDATE
        SET rating_stars = EXCLUDED.rating_stars, tasting_comment = EXCLUDED.tasting_comment
        "#,
    )
    .bind(recipe_id)
    .bind(user_id)
    .bind(stars.clamp(1, 5))
    .bind(comment)
    .execute(pool)
    .await?;

    let stats = sqlx::query(
        r#"
        SELECT COUNT(*)::int AS cnt, COALESCE(AVG(rating_stars::real), 0.0) AS avg_s
        FROM creator_recipe_verified_ratings
        WHERE recipe_id = $1
        "#,
    )
    .bind(recipe_id)
    .fetch_one(pool)
    .await?;
    let cnt: i32 = stats.try_get("cnt")?;
    let avg_s: f32 = stats.try_get("avg_s")?;

    let meta = sqlx::query(
        "SELECT verified_brews_count, is_creator_brew_verified FROM creator_world_recipes WHERE id = $1",
    )
    .bind(recipe_id)
    .fetch_optional(pool)
    .await?
    .ok_or(CreatorRecipeError::NotFound)?;
    let brews: i64 = meta.try_get("verified_brews_count")?;
    let tested: bool = meta.try_get("is_creator_brew_verified")?;
    let wilson = compute_wilson_promotion_score(avg_s, cnt, brews, tested);
    let next_status = if brews >= 10 && avg_s >= 4.4 {
        "WORLD_FEATURED_SPOTLIGHT"
    } else {
        "WORLD_COMMUNITY_PUBLISHED"
    };

    sqlx::query(
        r#"
        UPDATE creator_world_recipes
        SET ratings_count = $2, avg_taste_rating = $3, wilson_promotion_score = $4,
            publication_status = CASE
                WHEN publication_status = 'SOCIAL_ONLY' THEN publication_status
                ELSE $5::creator_recipe_publication_status
            END,
            updated_at = NOW()
        WHERE id = $1
        "#,
    )
    .bind(recipe_id)
    .bind(cnt)
    .bind(avg_s)
    .bind(wilson)
    .bind(next_status)
    .execute(pool)
    .await?;
    Ok(())
}
