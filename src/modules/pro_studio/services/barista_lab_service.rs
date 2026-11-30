use fred::{
    interfaces::KeysInterface,
    prelude::{Expiration, RedisValue},
};
use uuid::Uuid;

use crate::{
    core::{entitlements::Capability, storage::CloudinaryUploadSignature, AppState},
    modules::pro_studio::{
        dto::{
            GrinderCatalogDto, ProBaristaLabSettingsDto, ScalePreviewRequestDto, ScaledRecipeDto,
            SignProMediaRequest, UpdateProBaristaLabDto,
        },
        error::ProStudioError,
        grinder_scaler_math::scale_recipe_with_darcy_physics,
        repositories::{pro_studio_lab_repo, pro_studio_repo},
        services::identity_resolver_service,
    },
};

const REDIS_LAB_TTL_SECS: i64 = 3600;

fn cache_key(user_id: Uuid) -> String {
    format!("pro:lab:{user_id}")
}

pub async fn list_grinders(state: &AppState) -> Result<Vec<GrinderCatalogDto>, ProStudioError> {
    Ok(pro_studio_repo::list_grinders(&state.pool).await?)
}

pub async fn get_settings_unmasked(
    state: &AppState,
    user_id: Uuid,
) -> Result<ProBaristaLabSettingsDto, ProStudioError> {
    let key = cache_key(user_id);
    if let Some(rp) = state.redis.active_pool() {
        if let Ok(Some(raw)) = rp.next().get::<Option<String>, _>(&key).await {
            if let Ok(parsed) = serde_json::from_str::<ProBaristaLabSettingsDto>(&raw) {
                return Ok(parsed);
            }
        }
    }
    let cfg = pro_studio_lab_repo::fetch_barista_lab_settings(&state.pool, user_id).await?;
    cache_settings(state, user_id, &cfg).await;
    Ok(cfg)
}

async fn cache_settings(state: &AppState, user_id: Uuid, cfg: &ProBaristaLabSettingsDto) {
    if let Some(rp) = state.redis.active_pool() {
        if let Ok(serialized) = serde_json::to_string(cfg) {
            let key = cache_key(user_id);
            let _: Result<RedisValue, _> = rp
                .next()
                .set(&key, serialized, Some(Expiration::EX(REDIS_LAB_TTL_SECS)), None, false)
                .await;
        }
    }
}

pub async fn get_settings(
    state: &AppState,
    user_id: Uuid,
) -> Result<ProBaristaLabSettingsDto, ProStudioError> {
    let eff = identity_resolver_service::resolve_user_effective_tier(state, user_id).await?;
    if !eff.has_capability(Capability::ProBaristaLabSettings) {
        return Err(ProStudioError::ProTierRequired);
    }
    get_settings_unmasked(state, user_id).await
}

pub async fn update_settings(
    state: &AppState,
    user_id: Uuid,
    req: UpdateProBaristaLabDto,
) -> Result<ProBaristaLabSettingsDto, ProStudioError> {
    let eff = identity_resolver_service::resolve_user_effective_tier(state, user_id).await?;
    if !eff.has_capability(Capability::ProBaristaLabSettings) {
        return Err(ProStudioError::ProTierRequired);
    }
    if let Some(mpc) = req.custom_microns_per_click {
        if !(5.0..=150.0).contains(&mpc) {
            return Err(ProStudioError::InvalidGrinderCalibration(
                "Mikron per klik harus di antara 5.0 hingga 150.0 µm.".into(),
            ));
        }
    }
    let updated = pro_studio_lab_repo::upsert_barista_lab_settings(&state.pool, user_id, &req).await?;
    cache_settings(state, user_id, &updated).await;
    Ok(updated)
}

pub async fn resolve_active_grinder(
    state: &AppState,
    cfg: &ProBaristaLabSettingsDto,
) -> Option<GrinderCatalogDto> {
    if let (Some(name), Some(mpc)) = (&cfg.custom_grinder_name, cfg.custom_microns_per_click) {
        if !name.trim().is_empty() && mpc >= 5.0 {
            return Some(GrinderCatalogDto {
                grinder_code: "CUSTOM_GRINDER".into(),
                brand_name: "Custom".into(),
                model_name: name.trim().to_string(),
                burr_type: "User Calibrated".into(),
                microns_per_click: mpc,
                zero_burr_offset_microns: 0.0,
                min_clicks: 1.0,
                max_clicks: 150.0,
                click_step: 1.0,
                display_unit: "Clicks".into(),
                is_popular: false,
            });
        }
    }
    if let Some(code) = &cfg.active_grinder_code {
        if let Ok(Some(row)) = pro_studio_repo::find_grinder_by_code(&state.pool, code).await {
            return Some(row);
        }
    }
    None
}

pub async fn preview_scaled_recipe(
    state: &AppState,
    user_id: Uuid,
    req: &ScalePreviewRequestDto,
) -> Result<ScaledRecipeDto, ProStudioError> {
    let eff = identity_resolver_service::resolve_user_effective_tier(state, user_id).await?;
    if !eff.has_capability(Capability::ProBaristaLabSettings) {
        return Err(ProStudioError::ProTierRequired);
    }
    let cfg = get_settings_unmasked(state, user_id).await?;
    let grinder = resolve_active_grinder(state, &cfg).await;
    let target_dose = req.target_dose_g.unwrap_or(cfg.preferred_coffee_dose_g);
    Ok(scale_recipe_with_darcy_physics(
        req.orig_dose_g,
        req.orig_water_ml,
        req.orig_temp_c,
        req.orig_grind_microns,
        req.orig_duration_sec,
        &req.steps,
        target_dose,
        &cfg.flavor_bias_mode,
        grinder.as_ref(),
        cfg.user_zero_click_offset,
    ))
}

pub async fn sign_pro_media(
    state: &AppState,
    user_id: Uuid,
    req: &SignProMediaRequest,
) -> Result<CloudinaryUploadSignature, ProStudioError> {
    let effective = identity_resolver_service::resolve_user_effective_tier(state, user_id).await?;
    if !effective.has_capability(Capability::CustomSocialIdentity) {
        return Err(ProStudioError::ProTierRequired);
    }
    let (suffix, max_bytes) = match req.asset_kind.trim().to_ascii_lowercase().as_str() {
        "pro_avatar" | "avatar" => ("avatar", 60 * 1024),
        "pro_banner" | "banner" => ("banner", 100 * 1024),
        _ => return Err(ProStudioError::BadRequest("Jenis media harus 'pro_avatar' atau 'pro_banner'.".into())),
    };
    if req.size_bytes == 0 || req.size_bytes > max_bytes {
        return Err(ProStudioError::BadRequest("Ukuran gambar WebP melebihi batas paket Pro Studio.".into()));
    }
    let folder = format!("coffeelabs/pro_studio/{user_id}/{suffix}");
    state.cloudinary.generate_upload_signature(&folder, None).map_err(|e| ProStudioError::Internal(e.to_string()))
}
