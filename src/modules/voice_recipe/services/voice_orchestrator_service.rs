use std::time::Instant;

use bytes::Bytes;
use uuid::Uuid;

use crate::{
    core::{entitlements::Capability, jwt::JwtClaims, AppState},
    modules::{
        live_brew::services::live_brew_access_guard::resolve_live_user_tier_and_role,
        pro_studio::{
            grinder_scaler_math::translate_microns_to_grinder_clicks,
            repositories::pro_studio_repo,
            services::{barista_lab_service, identity_resolver_service},
        },
        voice_recipe::{
            dto::{VoiceCommandResponseDto, VoiceQuotaDto, VoiceRecipeDraftDto},
            error::VoiceRecipeError,
            repositories::voice_recipe_repo::{self, VoiceLogInsertParams},
            services::{
                deterministic_voice_fallback::detect_is_search_intent,
                llm_parser_cascade_service::{parse_recipe_cascade, parse_search_intent_cascade},
                provider_circuit_breaker::consume_daily_quota,
                stt_cascade_service::transcribe_audio_cascade,
            },
            stt_glossary::post_correct_coffee_transcript,
            voice_math_normalizer::normalize_raw_voice_recipe,
        },
    },
};

struct TranscriptRunMeta {
    user_id: Uuid,
    tier: String,
    cleaned: String,
    requested_mode: Option<String>,
    stt_enum: String,
    stt_label: String,
    stt_fb: bool,
    stt_ms: i32,
    audio_size: i32,
    duration_sec: f32,
    mime_type: String,
    quota: VoiceQuotaDto,
}

pub async fn process_audio_command(
    state: &AppState,
    claims: &JwtClaims,
    audio_bytes: Bytes,
    mime_type: &str,
    duration_sec: f32,
    requested_mode: Option<&str>,
) -> Result<VoiceCommandResponseDto, VoiceRecipeError> {
    let t0 = Instant::now();
    let audio_size = audio_bytes.len() as i32;
    let (tier, role) = resolve_live_user_tier_and_role(&state.pool, claims).await;
    let quota = consume_daily_quota(state, claims.sub, &tier, &role)
        .await
        .map_err(|q| VoiceRecipeError::DailyQuotaExceeded { limit: q.daily_limit, used: q.used_today })?;

    let stt = transcribe_audio_cascade(state, audio_bytes, mime_type).await?;
    let cleaned = post_correct_coffee_transcript(&stt.transcript);
    if cleaned.is_empty() {
        return Err(VoiceRecipeError::EmptyTranscript);
    }
    finish_parsed_transcript(
        state,
        TranscriptRunMeta {
            user_id: claims.sub, tier, cleaned, requested_mode: requested_mode.map(str::to_string),
            stt_enum: stt.provider_enum.into(), stt_label: stt.provider_label, stt_fb: stt.fallback_triggered,
            stt_ms: stt.latency_ms, audio_size, duration_sec, mime_type: mime_type.into(), quota,
        },
        t0,
    )
    .await
}

pub async fn process_text_command(
    state: &AppState,
    claims: &JwtClaims,
    raw_transcript: &str,
    requested_mode: Option<&str>,
) -> Result<VoiceCommandResponseDto, VoiceRecipeError> {
    let t0 = Instant::now();
    let cleaned = post_correct_coffee_transcript(raw_transcript);
    if cleaned.chars().count() < 3 {
        return Err(VoiceRecipeError::EmptyTranscript);
    }
    let (tier, role) = resolve_live_user_tier_and_role(&state.pool, claims).await;
    let quota = consume_daily_quota(state, claims.sub, &tier, &role)
        .await
        .map_err(|q| VoiceRecipeError::DailyQuotaExceeded { limit: q.daily_limit, used: q.used_today })?;

    finish_parsed_transcript(
        state,
        TranscriptRunMeta {
            user_id: claims.sub, tier, cleaned, requested_mode: requested_mode.map(str::to_string),
            stt_enum: "TEXT_BYPASS".into(), stt_label: "Voice Dictation / Text".into(), stt_fb: false,
            stt_ms: 0, audio_size: 0, duration_sec: 0.0, mime_type: "text/plain".into(), quota,
        },
        t0,
    )
    .await
}

async fn finish_parsed_transcript(
    state: &AppState,
    m: TranscriptRunMeta,
    t0: Instant,
) -> Result<VoiceCommandResponseDto, VoiceRecipeError> {
    let log_id = Uuid::now_v7();
    if detect_is_search_intent(&m.cleaned, m.requested_mode.as_deref()) {
        let llm = parse_search_intent_cascade(state, &m.cleaned).await;
        let total_ms = t0.elapsed().as_millis() as i32;
        spawn_audit_log(state, VoiceLogInsertParams {
            id: log_id, user_id: m.user_id, tier: m.tier, mode: "SEARCH_ANALYZE".into(),
            mime_type: m.mime_type, audio_size: m.audio_size, duration_sec: m.duration_sec,
            stt_enum: m.stt_enum, stt_fb: m.stt_fb, stt_ms: m.stt_ms,
            llm_enum: llm.provider_enum.into(), llm_fb: llm.fallback_triggered, llm_ms: llm.latency_ms,
            total_ms, cleaned_transcript: m.cleaned.clone(),
            normalized_json: serde_json::to_value(&llm.data).ok(),
            assumed_fields: Vec::new(), math_corrections: Vec::new(),
        });
        return Ok(VoiceCommandResponseDto {
            mode: "search".into(), cleaned_transcript: m.cleaned, draft: None,
            search_intent: Some(llm.data), quota: m.quota, stt_provider: m.stt_label,
            llm_provider: llm.provider_label, total_latency_ms: total_ms,
        });
    }

    let llm = parse_recipe_cascade(state, &m.cleaned).await;
    let norm = normalize_raw_voice_recipe(llm.data, &m.cleaned)?;
    let grinder_pill = resolve_pro_grinder_pill(state, m.user_id, norm.target_grind_microns).await;
    let total_ms = t0.elapsed().as_millis() as i32;

    let draft = VoiceRecipeDraftDto {
        source_voice_log_id: Some(log_id), cleaned_transcript: m.cleaned.clone(), title: norm.title,
        method_id: norm.method_id, method_display_name: norm.method_display_name, archetype: norm.archetype,
        bean_name: norm.bean_name, bean_origin: norm.bean_origin, bean_process: norm.bean_process,
        tasting_notes: norm.tasting_notes, coffee_dose_g: norm.coffee_dose_g,
        water_total_ml: norm.water_total_ml, ice_grams: norm.ice_grams, brew_ratio: norm.brew_ratio,
        primary_temp_c: norm.primary_temp_c, target_grind_microns: norm.target_grind_microns,
        grind_label: norm.grind_label, target_duration_sec: norm.target_duration_sec,
        pour_steps: norm.pour_steps, notes: norm.notes, assumed_fields: norm.assumed_fields.clone(),
        math_corrections_applied: norm.math_corrections_applied.clone(),
        translated_grinder_pill: grinder_pill, stt_provider: m.stt_label.clone(),
        llm_provider: llm.provider_label.clone(), total_latency_ms: total_ms,
    };

    spawn_audit_log(state, VoiceLogInsertParams {
        id: log_id, user_id: m.user_id, tier: m.tier, mode: "CREATE_RECIPE".into(),
        mime_type: m.mime_type, audio_size: m.audio_size, duration_sec: m.duration_sec,
        stt_enum: m.stt_enum, stt_fb: m.stt_fb, stt_ms: m.stt_ms,
        llm_enum: llm.provider_enum.into(), llm_fb: llm.fallback_triggered, llm_ms: llm.latency_ms,
        total_ms, cleaned_transcript: m.cleaned.clone(), normalized_json: serde_json::to_value(&draft).ok(),
        assumed_fields: norm.assumed_fields, math_corrections: norm.math_corrections_applied,
    });

    Ok(VoiceCommandResponseDto {
        mode: "create".into(), cleaned_transcript: m.cleaned, draft: Some(draft),
        search_intent: None, quota: m.quota, stt_provider: m.stt_label,
        llm_provider: llm.provider_label, total_latency_ms: total_ms,
    })
}

async fn resolve_pro_grinder_pill(state: &AppState, user_id: Uuid, target_microns: i32) -> Option<String> {
    let eff = identity_resolver_service::resolve_user_effective_tier(state, user_id).await.ok()?;
    if !eff.has_capability(Capability::ProBaristaLabSettings) { return None; }
    let lab = barista_lab_service::get_settings_unmasked(state, user_id).await.ok()?;
    let code = lab.active_grinder_code?;
    let found = pro_studio_repo::list_grinders(&state.pool).await.ok()?.into_iter().find(|g| g.grinder_code == code)?;
    Some(translate_microns_to_grinder_clicks(target_microns, &found, lab.user_zero_click_offset).formatted_pill)
}

fn spawn_audit_log(state: &AppState, params: VoiceLogInsertParams) {
    let pool = state.pool.clone();
    tokio::spawn(async move { let _ = voice_recipe_repo::insert_parse_log(&pool, params).await; });
}
