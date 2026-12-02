use axum::{
    extract::{Multipart, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use bytes::Bytes;
use serde_json::json;

use crate::{
    core::{extractors::AuthUser, AppState},
    modules::{
        live_brew::services::live_brew_access_guard::resolve_live_user_tier_and_role,
        voice_recipe::{
            dto::VoiceTextParseRequest,
            error::VoiceRecipeError,
            services::{provider_circuit_breaker::get_quota_status, voice_orchestrator_service},
        },
    },
};

const MAX_VOICE_BYTES: usize = 1_048_576;

pub async fn get_voice_quota(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> impl IntoResponse {
    let (tier, role) = resolve_live_user_tier_and_role(&state.pool, &claims).await;
    let quota = get_quota_status(&state, claims.sub, &tier, &role).await;
    (StatusCode::OK, Json(json!({ "success": true, "data": quota })))
}

pub async fn parse_voice_audio(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    mut multipart: Multipart,
) -> Result<impl IntoResponse, VoiceRecipeError> {
    let mut audio_bytes: Option<Bytes> = None;
    let mut mime_type = "audio/mp4".to_string();
    let mut duration_sec = 0.0f32;
    let mut requested_mode: Option<String> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| VoiceRecipeError::InvalidAudio(format!("Multipart audio rusak: {e}")))?
    {
        let name = field.name().unwrap_or("").to_string();
        if name == "audio" || name == "file" {
            if let Some(ct) = field.content_type() {
                mime_type = ct.to_string();
            }
            let bytes = field
                .bytes()
                .await
                .map_err(|e| VoiceRecipeError::InvalidAudio(format!("Gagal baca stream audio: {e}")))?;
            if bytes.len() > MAX_VOICE_BYTES {
                return Err(VoiceRecipeError::AudioTooLarge);
            }
            audio_bytes = Some(bytes);
        } else if name == "duration_sec" {
            if let Ok(txt) = field.text().await {
                duration_sec = txt.trim().parse::<f32>().unwrap_or(0.0);
            }
        } else if name == "mode" {
            if let Ok(txt) = field.text().await {
                let t = txt.trim().to_string();
                if !t.is_empty() { requested_mode = Some(t); }
            }
        }
    }

    let raw_audio = audio_bytes.ok_or_else(|| {
        VoiceRecipeError::InvalidAudio("Field multipart 'audio' tidak ditemukan.".into())
    })?;
    if raw_audio.is_empty() {
        return Err(VoiceRecipeError::InvalidAudio("File audio kosong.".into()));
    }

    let resp = voice_orchestrator_service::process_audio_command(
        &state,
        &claims,
        raw_audio,
        &mime_type,
        duration_sec,
        requested_mode.as_deref(),
    )
    .await?;

    Ok((StatusCode::OK, Json(json!({ "success": true, "data": resp }))))
}

pub async fn parse_voice_text(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<VoiceTextParseRequest>,
) -> Result<impl IntoResponse, VoiceRecipeError> {
    let resp = voice_orchestrator_service::process_text_command(
        &state,
        &claims,
        &req.transcript,
        req.mode.as_deref(),
    )
    .await?;
    Ok((StatusCode::OK, Json(json!({ "success": true, "data": resp }))))
}
