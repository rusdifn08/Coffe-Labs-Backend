use serde_json::json;
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

use crate::modules::{
    creator_recipes::{dto::PublishCreatorRecipeDto, wilson_ranker::compute_wilson_promotion_score},
    gamification::level_curve_math::compute_level_snapshot,
};

pub async fn insert_social_recipe_card_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    thread_id: Uuid,
    author_id: Uuid,
    recipe_id: Uuid,
    req: &PublishCreatorRecipeDto,
    ratio: f32,
) -> Result<(), sqlx::Error> {
    let attachment = json!({
        "type": "RECIPE_CARD",
        "recipe_id": recipe_id.to_string(),
        "title": req.title.trim(),
        "method_id": req.method_id.trim(),
        "method_name": req.method_display_name.trim(),
        "dose_g": req.coffee_dose_g,
        "water_ml": req.water_total_ml,
        "ratio_label": format!("1:{ratio:.0}"),
        "temp_c": req.primary_temp_c,
        "target_grind_microns": req.target_grind_microns,
        "duration_sec": req.target_duration_sec,
        "flavor_notes": req.flavor_profile_notes,
        "is_creator_world_recipe": true,
    });
    let body = if req.creator_story_notes.trim().is_empty() {
        format!(
            "Resep baru untuk {}: {} ({:.0}g / {:.0}ml • {}°C)",
            req.method_display_name.trim(),
            req.title.trim(),
            req.coffee_dose_g,
            req.water_total_ml,
            req.primary_temp_c,
        )
    } else {
        req.creator_story_notes.trim().to_string()
    };

    sqlx::query(
        r#"
        INSERT INTO social_threads (
            id, author_id, kind, depth_level, body_text, attachment_type, attachment_payload
        ) VALUES (
            $1, $2, 'CREATED_RECIPE'::thread_kind, 0, $3, 'RECIPE_CARD', $4
        )
        "#,
    )
    .bind(thread_id)
    .bind(author_id)
    .bind(body)
    .bind(attachment)
    .execute(&mut **tx)
    .await?;

    sqlx::query(
        "UPDATE user_profile_projections SET total_threads_count = total_threads_count + 1 WHERE user_id = $1",
    )
    .bind(author_id)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub async fn award_creator_brew_completion_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    recipe_id: Uuid,
    brewer_user_id: Uuid,
) -> Result<(), sqlx::Error> {
    let row = sqlx::query(
        r#"
        UPDATE creator_world_recipes
        SET verified_brews_count = verified_brews_count + 1,
            is_creator_brew_verified = is_creator_brew_verified OR (creator_user_id = $2),
            updated_at = NOW()
        WHERE id = $1
        RETURNING creator_user_id, verified_brews_count, ratings_count, avg_taste_rating, is_creator_brew_verified
        "#,
    )
    .bind(recipe_id)
    .bind(brewer_user_id)
    .fetch_optional(&mut **tx)
    .await?;

    let Some(r) = row else {
        return Ok(());
    };
    let creator_id: Uuid = r.try_get("creator_user_id")?;
    let brews: i64 = r.try_get("verified_brews_count")?;
    let ratings: i32 = r.try_get("ratings_count")?;
    let avg_star: f32 = r.try_get("avg_taste_rating")?;
    let tested: bool = r.try_get("is_creator_brew_verified")?;
    let wilson = compute_wilson_promotion_score(avg_star, ratings, brews, tested);

    sqlx::query("UPDATE creator_world_recipes SET wilson_promotion_score = $2 WHERE id = $1")
        .bind(recipe_id)
        .bind(wilson)
        .execute(&mut **tx)
        .await?;

    sqlx::query(
        r#"
        UPDATE user_profile_projections
        SET creator_total_recipe_brews = creator_total_recipe_brews + 1,
            total_recipe_tries_received = total_recipe_tries_received + 1,
            updated_at = NOW()
        WHERE user_id = $1
        "#,
    )
    .bind(creator_id)
    .execute(&mut **tx)
    .await?;

    if creator_id != brewer_user_id {
        let _ = sqlx::query(
            "INSERT INTO user_gamification_profiles (user_id) VALUES ($1) ON CONFLICT (user_id) DO NOTHING",
        )
        .bind(creator_id)
        .execute(&mut **tx)
        .await;

        if let Some(prof) = sqlx::query(
            "SELECT total_xp FROM user_gamification_profiles WHERE user_id = $1 FOR UPDATE",
        )
        .bind(creator_id)
        .fetch_optional(&mut **tx)
        .await?
        {
            let xp_after = prof.try_get::<i64, _>("total_xp")? + 15;
            let snap = compute_level_snapshot(xp_after);
            sqlx::query(
                r#"
                UPDATE user_gamification_profiles
                SET total_xp = $2, current_level = $3, barista_rank_title = $4,
                    level_start_xp = $5, next_level_xp = $6, level_progress_ratio = $7, updated_at = NOW()
                WHERE user_id = $1
                "#,
            )
            .bind(creator_id)
            .bind(xp_after)
            .bind(snap.level)
            .bind(snap.rank_title)
            .bind(snap.level_start_xp)
            .bind(snap.next_level_xp)
            .bind(snap.progress_ratio as f32)
            .execute(&mut **tx)
            .await?;
        }
    }
    Ok(())
}
