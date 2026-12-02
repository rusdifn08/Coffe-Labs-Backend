use serde_json::Value;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::modules::voice_recipe::{
    dto::{PersonalRecipeItemDto, SavePersonalRecipeDto},
    error::VoiceRecipeError,
};

pub struct VoiceLogInsertParams {
    pub id: Uuid,
    pub user_id: Uuid,
    pub tier: String,
    pub mode: String,
    pub mime_type: String,
    pub audio_size: i32,
    pub duration_sec: f32,
    pub stt_enum: String,
    pub stt_fb: bool,
    pub stt_ms: i32,
    pub llm_enum: String,
    pub llm_fb: bool,
    pub llm_ms: i32,
    pub total_ms: i32,
    pub cleaned_transcript: String,
    pub normalized_json: Option<Value>,
    pub assumed_fields: Vec<String>,
    pub math_corrections: Vec<String>,
}

pub async fn insert_parse_log(pool: &PgPool, p: VoiceLogInsertParams) -> Result<(), VoiceRecipeError> {
    let assumed = serde_json::to_value(&p.assumed_fields).unwrap_or_else(|_| Value::Array(vec![]));
    let corrections = serde_json::to_value(&p.math_corrections).unwrap_or_else(|_| Value::Array(vec![]));

    sqlx::query(
        r#"INSERT INTO voice_recipe_parse_logs (
            id, user_id, account_tier_snapshot, command_mode, audio_mime_type,
            audio_size_bytes, audio_duration_sec, stt_provider_used, stt_fallback_triggered,
            stt_latency_ms, llm_provider_used, llm_fallback_triggered, llm_latency_ms,
            total_pipeline_latency_ms, status, cleaned_transcript, normalized_recipe_json,
            assumed_fields_json, math_corrections_applied_json
        ) VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8::voice_stt_provider_kind, $9, $10,
            $11::voice_llm_provider_kind, $12, $13, $14, 'SUCCESS'::voice_parse_status_kind,
            $15, $16, $17, $18
        )"#,
    )
    .bind(p.id).bind(p.user_id).bind(&p.tier).bind(&p.mode).bind(&p.mime_type)
    .bind(p.audio_size.clamp(0, 1_048_576)).bind(p.duration_sec.clamp(0.0, 65.0))
    .bind(&p.stt_enum).bind(p.stt_fb).bind(p.stt_ms).bind(&p.llm_enum)
    .bind(p.llm_fb).bind(p.llm_ms).bind(p.total_ms).bind(&p.cleaned_transcript)
    .bind(&p.normalized_json).bind(&assumed).bind(&corrections)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn insert_personal_recipe(
    pool: &PgPool,
    user_id: Uuid,
    req: &SavePersonalRecipeDto,
) -> Result<PersonalRecipeItemDto, VoiceRecipeError> {
    let id = Uuid::now_v7();
    let steps_json = serde_json::to_value(&req.pour_steps).unwrap_or_else(|_| Value::Array(vec![]));
    let row = sqlx::query(
        r#"INSERT INTO user_personal_recipes (
            id, user_id, source_voice_log_id, created_via, title, method_id,
            method_display_name, archetype, bean_name, bean_origin, bean_process,
            coffee_dose_g, water_total_ml, ice_grams, brew_ratio, primary_temp_c,
            target_grind_microns, grind_label, target_duration_sec, pour_steps_json, notes
        ) VALUES (
            $1, $2, $3, 'VOICE_AI', $4, $5, $6, $7, $8, $9, $10,
            $11, $12, $13, $14, $15, $16, $17, $18, $19, $20
        )
        RETURNING id, title, method_id, method_display_name, bean_name,
                  coffee_dose_g, water_total_ml, brew_ratio, primary_temp_c,
                  target_duration_sec, created_at"#,
    )
    .bind(id).bind(user_id).bind(req.source_voice_log_id)
    .bind(req.title.trim()).bind(req.method_id.trim()).bind(req.method_display_name.trim())
    .bind(req.archetype.as_deref().unwrap_or("POUR_OVER"))
    .bind(req.bean_name.as_deref()).bind(req.bean_origin.as_deref()).bind(req.bean_process.as_deref())
    .bind(req.coffee_dose_g.clamp(5.0, 250.0)).bind(req.water_total_ml.clamp(15.0, 3000.0))
    .bind(req.ice_grams.unwrap_or(0.0).max(0.0)).bind(req.brew_ratio)
    .bind(req.primary_temp_c.clamp(4, 100)).bind(req.target_grind_microns.unwrap_or(650))
    .bind(req.grind_label.as_deref().unwrap_or("Medium-Fine"))
    .bind(req.target_duration_sec.clamp(15, 86_400)).bind(&steps_json)
    .bind(req.notes.as_deref().unwrap_or(""))
    .fetch_one(pool)
    .await?;

    if let Some(log_id) = req.source_voice_log_id {
        let _ = sqlx::query(
            "UPDATE voice_recipe_parse_logs SET saved_to_recipe_id = $1, was_edited_by_user = $2 WHERE id = $3",
        )
        .bind(id)
        .bind(req.was_edited_by_user.unwrap_or(false))
        .bind(log_id)
        .execute(pool)
        .await;
    }

    Ok(PersonalRecipeItemDto {
        id: row.try_get("id")?,
        title: row.try_get("title")?,
        method_id: row.try_get("method_id")?,
        method_display_name: row.try_get("method_display_name")?,
        bean_name: row.try_get("bean_name").ok().flatten(),
        coffee_dose_g: row.try_get("coffee_dose_g")?,
        water_total_ml: row.try_get("water_total_ml")?,
        brew_ratio: row.try_get("brew_ratio")?,
        primary_temp_c: row.try_get("primary_temp_c")?,
        target_duration_sec: row.try_get("target_duration_sec")?,
        created_at: row.try_get("created_at")?,
    })
}

pub async fn list_personal_recipes(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<PersonalRecipeItemDto>, VoiceRecipeError> {
    let rows = sqlx::query(
        r#"SELECT id, title, method_id, method_display_name, bean_name,
                  coffee_dose_g, water_total_ml, brew_ratio, primary_temp_c,
                  target_duration_sec, created_at
           FROM user_personal_recipes
           WHERE user_id = $1
           ORDER BY updated_at DESC LIMIT 60"#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        out.push(PersonalRecipeItemDto {
            id: r.try_get("id")?,
            title: r.try_get("title")?,
            method_id: r.try_get("method_id")?,
            method_display_name: r.try_get("method_display_name")?,
            bean_name: r.try_get("bean_name").ok().flatten(),
            coffee_dose_g: r.try_get("coffee_dose_g")?,
            water_total_ml: r.try_get("water_total_ml")?,
            brew_ratio: r.try_get("brew_ratio")?,
            primary_temp_c: r.try_get("primary_temp_c")?,
            target_duration_sec: r.try_get("target_duration_sec")?,
            created_at: r.try_get("created_at")?,
        });
    }
    Ok(out)
}
