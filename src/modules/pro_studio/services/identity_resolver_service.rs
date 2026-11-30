use chrono::Utc;
use serde_json::Value;
use uuid::Uuid;

use crate::{
    core::{
        entitlements::{resolve_effective_tier, AccountTier, Capability},
        AppState,
    },
    modules::{
        chat::services::moderation_normalizer::contains_multilingual_profanity,
        pro_studio::{
            dto::{AuthorIdentityBadgeDto, UpdateProProfileDto},
            error::ProStudioError,
            repositories::pro_studio_repo::{self, UserIdentityProjectionRow},
        },
    },
};

const IMPERSONATION_TERMS: &[&str] = &[
    "admin coffee labs",
    "official staff",
    "staff coffee labs",
    "superadmin",
    "moderator resmi",
    "customer service resmi",
];

pub fn validate_custom_barista_title(raw: &str) -> Result<String, ProStudioError> {
    let trimmed = raw.trim();
    if trimmed.chars().count() > 32 {
        return Err(ProStudioError::ProhibitedTitleText(
            "Custom title maksimal 32 karakter.".into(),
        ));
    }
    let lower = trimmed.to_ascii_lowercase();
    if IMPERSONATION_TERMS.iter().any(|t| lower.contains(t)) || contains_multilingual_profanity(trimmed) {
        return Err(ProStudioError::ProhibitedTitleText(
            "Title mengandung kata terlarang atau menyerupai gelar resmi staf Coffee Labs.".into(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn normalize_profile_theme(raw: Option<&str>, effective: AccountTier) -> String {
    let candidate = raw.unwrap_or("STANDARD_CREAM").trim().to_ascii_uppercase();
    match candidate.as_str() {
        "GOLD_OBSIDIAN_BRAND" | "ROYAL_ROASTERY_EMERALD" if effective == AccountTier::Business => {
            candidate
        }
        "SAPPHIRE_CLASSIC"
        | "ESPRESSO_NOIR"
        | "MATCHA_CREAM"
        | "TERRACOTTA_ROAST"
        | "CUSTOM_PHOTO_BANNER"
            if effective >= AccountTier::Pro =>
        {
            candidate
        }
        _ => "STANDARD_CREAM".to_string(),
    }
}

pub fn badge_from_projection_row(row: &UserIdentityProjectionRow) -> AuthorIdentityBadgeDto {
    let effective = resolve_effective_tier(
        &row.raw_tier,
        &row.role,
        row.subscription_expires_at,
        Utc::now(),
    );

    let (verified_kind, verified_color_hex, avatar_frame_kind, masked_title, masked_theme, masked_banner) =
        match effective {
            AccountTier::Business => (
                "BUSINESS_METALLIC_GOLD".to_string(),
                "#D97706".to_string(),
                "SQUIRCLE_GOLD_HALO".to_string(),
                row.custom_barista_title.clone(),
                row.profile_theme.clone(),
                row.banner_url.clone(),
            ),
            AccountTier::Pro => (
                "PRO_SAPPHIRE_BLUE".to_string(),
                "#2563EB".to_string(),
                "CIRCLE_PRO_RING".to_string(),
                row.custom_barista_title.clone(),
                row.profile_theme.clone(),
                row.banner_url.clone(),
            ),
            AccountTier::Trial => (
                "NONE".to_string(),
                "#78716C".to_string(),
                "CIRCLE_PLAIN".to_string(),
                None,
                "STANDARD_CREAM".to_string(),
                None,
            ),
        };

    AuthorIdentityBadgeDto {
        user_id: row.user_id,
        display_tier: effective.as_display_str().to_string(),
        verified_kind,
        verified_color_hex,
        avatar_frame_kind,
        custom_barista_title: masked_title,
        custom_title_icon: row.custom_title_icon.clone(),
        custom_title_color_hex: if effective >= AccountTier::Pro {
            row.custom_title_color_hex.clone()
        } else {
            None
        },
        profile_theme: masked_theme,
        avatar_url: row.avatar_url.clone(),
        banner_url: masked_banner,
        bio: row.bio.clone(),
        social_links_json: row.social_links_json.clone(),
        showcase_gear_json: if effective >= AccountTier::Pro && row.show_gear_on_profile {
            row.showcase_gear_json.clone()
        } else {
            Value::Array(Vec::new())
        },
        show_gear_on_profile: row.show_gear_on_profile,
        creator_total_world_recipes: row.creator_total_world_recipes,
        creator_total_recipe_brews: row.creator_total_recipe_brews,
    }
}

pub async fn resolve_user_effective_tier(state: &AppState, user_id: Uuid) -> Result<AccountTier, ProStudioError> {
    let (raw_tier, role, exp) = pro_studio_repo::fetch_user_entitlement_tuple(&state.pool, user_id).await?;
    Ok(resolve_effective_tier(&raw_tier, &role, exp, Utc::now()))
}

pub async fn get_my_identity(
    state: &AppState,
    user_id: Uuid,
) -> Result<AuthorIdentityBadgeDto, ProStudioError> {
    let row = pro_studio_repo::fetch_identity_projection_row(&state.pool, user_id)
        .await?
        .ok_or_else(|| ProStudioError::BadRequest("Profil pengguna tidak ditemukan.".into()))?;
    Ok(badge_from_projection_row(&row))
}

pub async fn update_my_identity(
    state: &AppState,
    user_id: Uuid,
    mut req: UpdateProProfileDto,
) -> Result<AuthorIdentityBadgeDto, ProStudioError> {
    let effective = resolve_user_effective_tier(state, user_id).await?;
    if !effective.has_capability(Capability::CustomSocialIdentity) {
        return Err(ProStudioError::ProTierRequired);
    }

    if let Some(title) = req.custom_barista_title.take() {
        let clean = validate_custom_barista_title(&title)?;
        req.custom_barista_title = if clean.is_empty() { None } else { Some(clean) };
    }
    if let Some(bio) = req.bio.as_ref() {
        if contains_multilingual_profanity(bio) {
            return Err(ProStudioError::ProhibitedTitleText(
                "Bio mengandung kata yang tidak pantas.".into(),
            ));
        }
    }

    let theme = normalize_profile_theme(req.profile_theme.as_deref(), effective);
    pro_studio_repo::upsert_pro_identity(&state.pool, user_id, &req, &theme).await?;
    get_my_identity(state, user_id).await
}
