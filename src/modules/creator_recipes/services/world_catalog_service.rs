use uuid::Uuid;

use crate::{
    core::{entitlements::Capability, AppState},
    modules::{
        creator_recipes::{
            dto::{PourStepInputDto, WorldRecipeItemDto, WorldRecipeQuery},
            error::CreatorRecipeError,
            repositories::creator_recipe_repo::{self, CreatorWorldRecipeRow},
        },
        pro_studio::{
            dto::{GrinderCatalogDto, ProBaristaLabSettingsDto, ScalePourStepInput},
            grinder_scaler_math::scale_recipe_with_darcy_physics,
            services::{barista_lab_service, identity_resolver_service},
        },
    },
};

pub fn to_item_dto(
    row: &CreatorWorldRecipeRow,
    viewer_lab: Option<(&ProBaristaLabSettingsDto, Option<&GrinderCatalogDto>)>,
) -> WorldRecipeItemDto {
    let badge = identity_resolver_service::badge_from_projection_row(&row.to_projection_row());
    let scaled_preview = viewer_lab.and_then(|(lab, grinder)| {
        if !lab.auto_scale_world_recipes {
            return None;
        }
        let steps_parsed: Vec<PourStepInputDto> =
            serde_json::from_value(row.pour_steps_json.clone()).unwrap_or_default();
        let scale_steps: Vec<ScalePourStepInput> = steps_parsed
            .into_iter()
            .map(|s| ScalePourStepInput {
                step_num: s.step_num,
                title: s.title,
                start_sec: s.start_sec,
                end_sec: s.end_sec,
                pour_ml: s.pour_ml,
            })
            .collect();
        Some(scale_recipe_with_darcy_physics(
            row.coffee_dose_g,
            row.water_total_ml,
            row.primary_temp_c,
            row.target_grind_microns,
            row.target_duration_sec,
            &scale_steps,
            lab.preferred_coffee_dose_g,
            &lab.flavor_bias_mode,
            grinder,
            lab.user_zero_click_offset,
        ))
    });

    WorldRecipeItemDto {
        id: row.id,
        recipe_slug: row.recipe_slug.clone(),
        recipe_version: row.recipe_version,
        title: row.title.clone(),
        subtitle_tagline: row.subtitle_tagline.clone(),
        method_id: row.method_id.clone(),
        method_display_name: row.method_display_name.clone(),
        archetype: row.archetype.clone(),
        coffee_dose_g: row.coffee_dose_g,
        water_total_ml: row.water_total_ml,
        ice_grams: row.ice_grams,
        brew_ratio: row.brew_ratio,
        primary_temp_c: row.primary_temp_c,
        secondary_temp_c: row.secondary_temp_c,
        target_grind_microns: row.target_grind_microns,
        grind_label: row.grind_label.clone(),
        target_duration_sec: row.target_duration_sec,
        pour_steps_json: row.pour_steps_json.clone(),
        recommended_roast_levels: row.recommended_roast_levels.clone(),
        recommended_processes: row.recommended_processes.clone(),
        flavor_profile_notes: row.flavor_profile_notes.clone(),
        creator_story_notes: row.creator_story_notes.clone(),
        publication_status: row.publication_status.clone(),
        is_creator_brew_verified: row.is_creator_brew_verified,
        verified_brews_count: row.verified_brews_count,
        ratings_count: row.ratings_count,
        avg_taste_rating: row.avg_taste_rating,
        wilson_promotion_score: row.wilson_promotion_score,
        creator_user_id: row.creator_user_id,
        creator_username: row.creator_username.clone(),
        creator_display_name: row.creator_display_name.clone(),
        creator_badge: badge,
        scaled_preview,
    }
}

pub async fn list_world_recipes(
    state: &AppState,
    viewer_id: Option<Uuid>,
    query: WorldRecipeQuery,
) -> Result<Vec<WorldRecipeItemDto>, CreatorRecipeError> {
    let source = query
        .source
        .unwrap_or_else(|| "ALL".into())
        .trim()
        .to_ascii_uppercase();
    let rows = creator_recipe_repo::list_world_recipes(
        &state.pool,
        &source,
        query.method_id.as_deref().filter(|s| !s.trim().is_empty()),
        query.search.as_deref().filter(|s| !s.trim().is_empty()),
        query.limit.unwrap_or(40),
        query.offset.unwrap_or(0),
    )
    .await?;

    let mut viewer_lab_cfg: Option<(ProBaristaLabSettingsDto, Option<GrinderCatalogDto>)> = None;
    if let Some(vid) = viewer_id {
        if let Ok(eff) = identity_resolver_service::resolve_user_effective_tier(state, vid).await {
            if eff.has_capability(Capability::ProBaristaLabSettings) {
                if let Ok(cfg) = barista_lab_service::get_settings_unmasked(state, vid).await {
                    let grinder = barista_lab_service::resolve_active_grinder(state, &cfg).await;
                    viewer_lab_cfg = Some((cfg, grinder));
                }
            }
        }
    }
    let lab_ref = viewer_lab_cfg.as_ref().map(|(c, g)| (c, g.as_ref()));
    Ok(rows.iter().map(|r| to_item_dto(r, lab_ref)).collect())
}
