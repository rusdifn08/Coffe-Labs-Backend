use serde_json::Value;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::modules::pro_studio::dto::{ProBaristaLabSettingsDto, UpdateProBaristaLabDto};

pub async fn fetch_barista_lab_settings(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<ProBaristaLabSettingsDto, sqlx::Error> {
    let row = sqlx::query(
        r#"
        SELECT active_grinder_code, custom_grinder_name, custom_microns_per_click,
               user_zero_click_offset, owned_gear_vault_json, auto_scale_world_recipes,
               preferred_coffee_dose_g, preferred_brew_ratio, flavor_bias_mode,
               water_profile_preset, custom_water_gh_ppm, custom_water_kh_ppm,
               tts_voice_enabled, tts_language_mode, tts_pre_alert_lead_sec,
               tts_speech_rate, tts_voice_pitch, ambient_brew_soundscape
        FROM user_pro_barista_lab_settings
        WHERE user_id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    let Some(r) = row else {
        return Ok(ProBaristaLabSettingsDto::default());
    };
    let d = ProBaristaLabSettingsDto::default();
    Ok(ProBaristaLabSettingsDto {
        active_grinder_code: r.try_get("active_grinder_code").ok().flatten().or(d.active_grinder_code),
        custom_grinder_name: r.try_get("custom_grinder_name").ok().flatten(),
        custom_microns_per_click: r.try_get("custom_microns_per_click").ok().flatten(),
        user_zero_click_offset: r.try_get("user_zero_click_offset").unwrap_or(d.user_zero_click_offset),
        owned_gear_vault_json: r.try_get("owned_gear_vault_json").unwrap_or(Value::Array(Vec::new())),
        auto_scale_world_recipes: r.try_get("auto_scale_world_recipes").unwrap_or(d.auto_scale_world_recipes),
        preferred_coffee_dose_g: r.try_get("preferred_coffee_dose_g").unwrap_or(d.preferred_coffee_dose_g),
        preferred_brew_ratio: r.try_get("preferred_brew_ratio").unwrap_or(d.preferred_brew_ratio),
        flavor_bias_mode: r.try_get("flavor_bias_mode").unwrap_or(d.flavor_bias_mode),
        water_profile_preset: r.try_get("water_profile_preset").unwrap_or(d.water_profile_preset),
        custom_water_gh_ppm: r.try_get::<Option<i16>, _>("custom_water_gh_ppm").ok().flatten().unwrap_or(d.custom_water_gh_ppm),
        custom_water_kh_ppm: r.try_get::<Option<i16>, _>("custom_water_kh_ppm").ok().flatten().unwrap_or(d.custom_water_kh_ppm),
        tts_voice_enabled: r.try_get("tts_voice_enabled").unwrap_or(d.tts_voice_enabled),
        tts_language_mode: r.try_get("tts_language_mode").unwrap_or(d.tts_language_mode),
        tts_pre_alert_lead_sec: r.try_get("tts_pre_alert_lead_sec").unwrap_or(d.tts_pre_alert_lead_sec),
        tts_speech_rate: r.try_get("tts_speech_rate").unwrap_or(d.tts_speech_rate),
        tts_voice_pitch: r.try_get("tts_voice_pitch").unwrap_or(d.tts_voice_pitch),
        ambient_brew_soundscape: r.try_get("ambient_brew_soundscape").unwrap_or(d.ambient_brew_soundscape),
    })
}

pub async fn upsert_barista_lab_settings(
    pool: &PgPool,
    user_id: Uuid,
    req: &UpdateProBaristaLabDto,
) -> Result<ProBaristaLabSettingsDto, sqlx::Error> {
    let cur = fetch_barista_lab_settings(pool, user_id).await?;
    let active_grinder = req.active_grinder_code.clone().or(cur.active_grinder_code);
    let custom_name = req.custom_grinder_name.clone().or(cur.custom_grinder_name);
    let custom_mpc = req.custom_microns_per_click.or(cur.custom_microns_per_click);
    let zero_off = req.user_zero_click_offset.unwrap_or(cur.user_zero_click_offset).clamp(-30.0, 30.0);
    let gear = req.owned_gear_vault_json.clone().unwrap_or(cur.owned_gear_vault_json);
    let auto_scale = req.auto_scale_world_recipes.unwrap_or(cur.auto_scale_world_recipes);
    let dose = req.preferred_coffee_dose_g.unwrap_or(cur.preferred_coffee_dose_g).clamp(8.0, 60.0);
    let ratio = req.preferred_brew_ratio.unwrap_or(cur.preferred_brew_ratio).clamp(10.0, 20.0);
    let bias = req.flavor_bias_mode.clone().unwrap_or(cur.flavor_bias_mode);
    let water = req.water_profile_preset.clone().unwrap_or(cur.water_profile_preset);
    let gh = req.custom_water_gh_ppm.unwrap_or(cur.custom_water_gh_ppm).clamp(10, 300);
    let kh = req.custom_water_kh_ppm.unwrap_or(cur.custom_water_kh_ppm).clamp(5, 200);
    let tts_on = req.tts_voice_enabled.unwrap_or(cur.tts_voice_enabled);
    let tts_lang = req.tts_language_mode.clone().unwrap_or(cur.tts_language_mode);
    let tts_lead = req.tts_pre_alert_lead_sec.unwrap_or(cur.tts_pre_alert_lead_sec).clamp(2, 10);
    let tts_rate = req.tts_speech_rate.unwrap_or(cur.tts_speech_rate).clamp(0.75, 1.35);
    let tts_pitch = req.tts_voice_pitch.unwrap_or(cur.tts_voice_pitch).clamp(0.8, 1.25);
    let soundscape = req.ambient_brew_soundscape.clone().unwrap_or(cur.ambient_brew_soundscape);

    sqlx::query(
        r#"
        INSERT INTO user_pro_barista_lab_settings (
            user_id, active_grinder_code, custom_grinder_name, custom_microns_per_click,
            user_zero_click_offset, owned_gear_vault_json, auto_scale_world_recipes,
            preferred_coffee_dose_g, preferred_brew_ratio, flavor_bias_mode, water_profile_preset,
            custom_water_gh_ppm, custom_water_kh_ppm, tts_voice_enabled, tts_language_mode,
            tts_pre_alert_lead_sec, tts_speech_rate, tts_voice_pitch, ambient_brew_soundscape, updated_at
        ) VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, NOW()
        )
        ON CONFLICT (user_id) DO UPDATE SET
            active_grinder_code = EXCLUDED.active_grinder_code,
            custom_grinder_name = EXCLUDED.custom_grinder_name,
            custom_microns_per_click = EXCLUDED.custom_microns_per_click,
            user_zero_click_offset = EXCLUDED.user_zero_click_offset,
            owned_gear_vault_json = EXCLUDED.owned_gear_vault_json,
            auto_scale_world_recipes = EXCLUDED.auto_scale_world_recipes,
            preferred_coffee_dose_g = EXCLUDED.preferred_coffee_dose_g,
            preferred_brew_ratio = EXCLUDED.preferred_brew_ratio,
            flavor_bias_mode = EXCLUDED.flavor_bias_mode,
            water_profile_preset = EXCLUDED.water_profile_preset,
            custom_water_gh_ppm = EXCLUDED.custom_water_gh_ppm,
            custom_water_kh_ppm = EXCLUDED.custom_water_kh_ppm,
            tts_voice_enabled = EXCLUDED.tts_voice_enabled,
            tts_language_mode = EXCLUDED.tts_language_mode,
            tts_pre_alert_lead_sec = EXCLUDED.tts_pre_alert_lead_sec,
            tts_speech_rate = EXCLUDED.tts_speech_rate,
            tts_voice_pitch = EXCLUDED.tts_voice_pitch,
            ambient_brew_soundscape = EXCLUDED.ambient_brew_soundscape,
            updated_at = NOW()
        "#,
    )
    .bind(user_id)
    .bind(&active_grinder)
    .bind(&custom_name)
    .bind(custom_mpc)
    .bind(zero_off)
    .bind(&gear)
    .bind(auto_scale)
    .bind(dose)
    .bind(ratio)
    .bind(&bias)
    .bind(&water)
    .bind(gh)
    .bind(kh)
    .bind(tts_on)
    .bind(&tts_lang)
    .bind(tts_lead)
    .bind(tts_rate)
    .bind(tts_pitch)
    .bind(&soundscape)
    .execute(pool)
    .await?;

    fetch_barista_lab_settings(pool, user_id).await
}
