use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::modules::pro_studio::dto::{GrinderCatalogDto, UpdateProProfileDto};

#[derive(Debug, Clone)]
pub struct UserIdentityProjectionRow {
    pub user_id: Uuid,
    pub raw_tier: String,
    pub role: String,
    pub subscription_expires_at: Option<DateTime<Utc>>,
    pub custom_barista_title: Option<String>,
    pub custom_title_icon: String,
    pub custom_title_color_hex: Option<String>,
    pub profile_theme: String,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub bio: String,
    pub social_links_json: Value,
    pub showcase_gear_json: Value,
    pub show_gear_on_profile: bool,
    pub creator_total_world_recipes: i32,
    pub creator_total_recipe_brews: i64,
}

pub async fn fetch_user_entitlement_tuple(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<(String, String, Option<DateTime<Utc>>), sqlx::Error> {
    let row = sqlx::query(
        "SELECT tier, role, subscription_expires_at FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    Ok(match row {
        Some(r) => (
            r.try_get("tier").unwrap_or_else(|_| "trial".into()),
            r.try_get("role").unwrap_or_else(|_| "user".into()),
            r.try_get("subscription_expires_at").ok().flatten(),
        ),
        None => ("trial".into(), "user".into(), None),
    })
}

pub async fn fetch_identity_projection_row(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Option<UserIdentityProjectionRow>, sqlx::Error> {
    let row = sqlx::query(
        r#"
        SELECT u.id AS user_id, u.tier AS raw_tier, u.role, u.subscription_expires_at,
               p.custom_barista_title, p.custom_title_icon, p.custom_title_color_hex,
               p.profile_theme::text AS profile_theme, p.avatar_url, p.banner_url,
               COALESCE(p.bio, '') AS bio,
               COALESCE(p.social_links_json, '{}'::jsonb) AS social_links_json,
               COALESCE(p.showcase_gear_json, '[]'::jsonb) AS showcase_gear_json,
               COALESCE(p.show_gear_on_profile, TRUE) AS show_gear_on_profile,
               COALESCE(p.creator_total_world_recipes, 0) AS creator_total_world_recipes,
               COALESCE(p.creator_total_recipe_brews, 0) AS creator_total_recipe_brews
        FROM users u
        LEFT JOIN user_profile_projections p ON p.user_id = u.id
        WHERE u.id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|r| UserIdentityProjectionRow {
        user_id: r.try_get("user_id").unwrap_or(user_id),
        raw_tier: r.try_get("raw_tier").unwrap_or_else(|_| "trial".into()),
        role: r.try_get("role").unwrap_or_else(|_| "user".into()),
        subscription_expires_at: r.try_get("subscription_expires_at").ok().flatten(),
        custom_barista_title: r.try_get("custom_barista_title").ok().flatten(),
        custom_title_icon: r.try_get("custom_title_icon").unwrap_or_else(|_| "sparkles".into()),
        custom_title_color_hex: r.try_get("custom_title_color_hex").ok().flatten(),
        profile_theme: r.try_get("profile_theme").unwrap_or_else(|_| "STANDARD_CREAM".into()),
        avatar_url: r.try_get("avatar_url").ok().flatten(),
        banner_url: r.try_get("banner_url").ok().flatten(),
        bio: r.try_get("bio").unwrap_or_default(),
        social_links_json: r.try_get("social_links_json").unwrap_or(Value::Object(Default::default())),
        showcase_gear_json: r.try_get("showcase_gear_json").unwrap_or(Value::Array(Vec::new())),
        show_gear_on_profile: r.try_get("show_gear_on_profile").unwrap_or(true),
        creator_total_world_recipes: r.try_get("creator_total_world_recipes").unwrap_or(0),
        creator_total_recipe_brews: r.try_get("creator_total_recipe_brews").unwrap_or(0),
    }))
}

pub async fn upsert_pro_identity(
    pool: &PgPool,
    user_id: Uuid,
    req: &UpdateProProfileDto,
    theme: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO user_profile_projections (user_id, username, display_name)
        SELECT id, LEFT(username, 40), LEFT(COALESCE(NULLIF(full_name, ''), username), 80)
        FROM users WHERE id = $1
        ON CONFLICT (user_id) DO NOTHING
        "#,
    )
    .bind(user_id)
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        UPDATE user_profile_projections
        SET custom_barista_title = $2,
            custom_title_icon = COALESCE(NULLIF($3, ''), custom_title_icon),
            custom_title_color_hex = $4,
            profile_theme = $5::profile_theme_preset,
            bio = COALESCE($6, bio),
            avatar_url = COALESCE(NULLIF($7, ''), avatar_url),
            avatar_cloudinary_public_id = COALESCE(NULLIF($8, ''), avatar_cloudinary_public_id),
            avatar_blurhash = COALESCE(NULLIF($9, ''), avatar_blurhash),
            banner_url = COALESCE(NULLIF($10, ''), banner_url),
            banner_cloudinary_public_id = COALESCE(NULLIF($11, ''), banner_cloudinary_public_id),
            banner_blurhash = COALESCE(NULLIF($12, ''), banner_blurhash),
            social_links_json = COALESCE($13, social_links_json),
            showcase_gear_json = COALESCE($14, showcase_gear_json),
            show_gear_on_profile = COALESCE($15, show_gear_on_profile),
            updated_at = NOW()
        WHERE user_id = $1
        "#,
    )
    .bind(user_id)
    .bind(req.custom_barista_title.as_deref())
    .bind(req.custom_title_icon.as_deref().unwrap_or("sparkles"))
    .bind(req.custom_title_color_hex.as_deref())
    .bind(theme)
    .bind(req.bio.as_deref())
    .bind(req.avatar_url.as_deref())
    .bind(req.avatar_cloudinary_public_id.as_deref())
    .bind(req.avatar_blurhash.as_deref())
    .bind(req.banner_url.as_deref())
    .bind(req.banner_cloudinary_public_id.as_deref())
    .bind(req.banner_blurhash.as_deref())
    .bind(&req.social_links_json)
    .bind(&req.showcase_gear_json)
    .bind(req.show_gear_on_profile)
    .execute(pool)
    .await?;

    if let Some(av) = req.avatar_url.as_deref().filter(|s| !s.trim().is_empty()) {
        let _ = sqlx::query("UPDATE users SET avatar_url = $2, updated_at = NOW() WHERE id = $1")
            .bind(user_id)
            .bind(av)
            .execute(pool)
            .await;
    }
    Ok(())
}

pub async fn list_grinders(pool: &PgPool) -> Result<Vec<GrinderCatalogDto>, sqlx::Error> {
    sqlx::query_as::<_, GrinderCatalogDto>(
        r#"
        SELECT grinder_code, brand_name, model_name, burr_type, microns_per_click,
               zero_burr_offset_microns, min_clicks, max_clicks, click_step, display_unit, is_popular
        FROM grinder_calibration_catalog
        ORDER BY is_popular DESC, brand_name ASC, model_name ASC
        "#,
    )
    .fetch_all(pool)
    .await
}

pub async fn find_grinder_by_code(
    pool: &PgPool,
    code: &str,
) -> Result<Option<GrinderCatalogDto>, sqlx::Error> {
    sqlx::query_as::<_, GrinderCatalogDto>(
        r#"
        SELECT grinder_code, brand_name, model_name, burr_type, microns_per_click,
               zero_burr_offset_microns, min_clicks, max_clicks, click_step, display_unit, is_popular
        FROM grinder_calibration_catalog
        WHERE grinder_code = $1
        "#,
    )
    .bind(code)
    .fetch_optional(pool)
    .await
}
