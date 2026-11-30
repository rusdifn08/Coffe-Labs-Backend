use uuid::Uuid;

use crate::{
    core::{entitlements::Capability, AppState},
    modules::{
        creator_recipes::{
            dto::{
                CreatorMyRecipesResponseDto, PublishCreatorRecipeDto, RateCreatorRecipeDto,
                WorldRecipeItemDto,
            },
            error::CreatorRecipeError,
            recipe_physics_validator::validate_recipe_physics,
            repositories::{
                creator_recipe_mutation_repo, creator_recipe_repo, creator_recipe_social_repo,
            },
            services::world_catalog_service::to_item_dto,
        },
        pro_studio::services::identity_resolver_service,
        seller_store::services::seller_store_service::normalize_store_slug,
    },
};

pub async fn publish_recipe(
    state: &AppState,
    user_id: Uuid,
    req: PublishCreatorRecipeDto,
) -> Result<WorldRecipeItemDto, CreatorRecipeError> {
    let eff = identity_resolver_service::resolve_user_effective_tier(state, user_id)
        .await
        .map_err(|_| CreatorRecipeError::ProTierRequired)?;
    if !eff.has_capability(Capability::PublishWorldRecipe) {
        return Err(CreatorRecipeError::ProTierRequired);
    }

    let ratio = validate_recipe_physics(&req)?;
    let recipe_id = Uuid::now_v7();
    let slug = format!(
        "{}-{}",
        normalize_store_slug(&req.title),
        &recipe_id.to_string()[..8]
    );
    let status_str = if req.publish_to_world_recipes {
        "WORLD_COMMUNITY_PUBLISHED"
    } else {
        "SOCIAL_ONLY"
    };
    let thread_id = req.share_to_social_coffee.then(Uuid::now_v7);

    let mut tx = state.pool.begin().await?;
    creator_recipe_repo::insert_recipe_in_tx(
        &mut tx,
        recipe_id,
        user_id,
        eff.as_display_str(),
        &slug,
        &req,
        ratio,
        status_str,
        thread_id,
    )
    .await?;

    if let Some(tid) = thread_id {
        creator_recipe_social_repo::insert_social_recipe_card_in_tx(
            &mut tx, tid, user_id, recipe_id, &req, ratio,
        )
        .await?;
    }
    tx.commit().await?;

    let row = creator_recipe_repo::find_world_recipe_by_id(&state.pool, recipe_id)
        .await?
        .ok_or(CreatorRecipeError::NotFound)?;
    Ok(to_item_dto(&row, None))
}

pub async fn list_my_recipes(
    state: &AppState,
    user_id: Uuid,
) -> Result<CreatorMyRecipesResponseDto, CreatorRecipeError> {
    let rows = creator_recipe_repo::list_creator_recipes(&state.pool, user_id).await?;
    let total_published = rows.len() as i32;
    let total_verified_brews: i64 = rows.iter().map(|r| r.verified_brews_count).sum();
    let recipes: Vec<WorldRecipeItemDto> = rows.iter().map(|r| to_item_dto(r, None)).collect();
    Ok(CreatorMyRecipesResponseDto {
        total_published,
        total_verified_brews,
        total_creator_exp: total_verified_brews * 15,
        recipes,
    })
}

pub async fn update_recipe(
    state: &AppState,
    user_id: Uuid,
    recipe_id: Uuid,
    req: PublishCreatorRecipeDto,
) -> Result<WorldRecipeItemDto, CreatorRecipeError> {
    let ratio = validate_recipe_physics(&req)?;
    creator_recipe_mutation_repo::update_creator_recipe(&state.pool, recipe_id, user_id, &req, ratio)
        .await?;
    let row = creator_recipe_repo::find_world_recipe_by_id(&state.pool, recipe_id)
        .await?
        .ok_or(CreatorRecipeError::NotFound)?;
    Ok(to_item_dto(&row, None))
}

pub async fn archive_recipe(
    state: &AppState,
    user_id: Uuid,
    recipe_id: Uuid,
) -> Result<(), CreatorRecipeError> {
    creator_recipe_mutation_repo::archive_creator_recipe(&state.pool, recipe_id, user_id).await
}

pub async fn rate_recipe(
    state: &AppState,
    user_id: Uuid,
    recipe_id: Uuid,
    req: RateCreatorRecipeDto,
) -> Result<(), CreatorRecipeError> {
    creator_recipe_mutation_repo::rate_verified_recipe(
        &state.pool,
        recipe_id,
        user_id,
        req.rating_stars,
        req.tasting_comment.as_deref(),
    )
    .await
}
