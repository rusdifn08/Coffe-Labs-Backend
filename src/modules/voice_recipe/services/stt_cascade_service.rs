use std::time::{Duration, Instant};

use bytes::Bytes;
use reqwest::multipart::{Form, Part};
use secrecy::ExposeSecret;
use serde::Deserialize;
use tracing::warn;

use crate::{
    core::AppState,
    modules::voice_recipe::{
        error::VoiceRecipeError,
        services::provider_circuit_breaker::{is_provider_open, trip_provider_cooldown},
        stt_glossary::COFFEE_WHISPER_PROMPT,
    },
};

pub struct SttResult {
    pub transcript: String,
    pub provider_enum: &'static str,
    pub provider_label: String,
    pub fallback_triggered: bool,
    pub latency_ms: i32,
}

#[derive(Deserialize)]
struct OpenAiWhisperResp {
    text: Option<String>,
}

#[derive(Deserialize)]
struct CfResp {
    result: Option<OpenAiWhisperResp>,
}

pub async fn transcribe_audio_cascade(
    state: &AppState,
    audio_bytes: Bytes,
    mime_type: &str,
) -> Result<SttResult, VoiceRecipeError> {
    let ext = if mime_type.contains("ogg") || mime_type.contains("opus") { "ogg" }
        else if mime_type.contains("wav") { "wav" }
        else { "m4a" };
    let file_name = format!("voice_cmd.{ext}");
    let mut fallback_triggered = false;

    if let Some(secret) = state.config.groq_api_key.as_ref() {
        if !is_provider_open(state, "stt:groq").await {
            let t0 = Instant::now();
            match call_groq_whisper(secret.expose_secret(), &audio_bytes, &file_name, mime_type).await {
                Ok(text) if !text.trim().is_empty() => {
                    return Ok(SttResult {
                        transcript: text,
                        provider_enum: "GROQ_WHISPER_TURBO",
                        provider_label: "Groq Whisper v3 Turbo".into(),
                        fallback_triggered: false,
                        latency_ms: t0.elapsed().as_millis() as i32,
                    });
                }
                Ok(_) => return Err(VoiceRecipeError::EmptyTranscript),
                Err(cooldown_sec) => {
                    fallback_triggered = true;
                    if cooldown_sec > 0 {
                        trip_provider_cooldown(state, "stt:groq", cooldown_sec).await;
                    }
                }
            }
        } else {
            fallback_triggered = true;
        }
    }

    if let (Some(cf_acc), Some(cf_tok)) = (
        state.config.cf_account_id.as_deref(),
        state.config.cf_api_token.as_ref(),
    ) {
        if !is_provider_open(state, "stt:cloudflare").await {
            let t0 = Instant::now();
            match call_cf_whisper(cf_acc, cf_tok.expose_secret(), &audio_bytes).await {
                Ok(text) if !text.trim().is_empty() => {
                    return Ok(SttResult {
                        transcript: text,
                        provider_enum: "CLOUDFLARE_WHISPER_TURBO",
                        provider_label: "Cloudflare Whisper Turbo".into(),
                        fallback_triggered,
                        latency_ms: t0.elapsed().as_millis() as i32,
                    });
                }
                Ok(_) => return Err(VoiceRecipeError::EmptyTranscript),
                Err(cooldown_sec) => {
                    if cooldown_sec > 0 {
                        trip_provider_cooldown(state, "stt:cloudflare", cooldown_sec).await;
                    }
                }
            }
        }
    }

    Err(VoiceRecipeError::AllProvidersBusy(
        "Layanan transkripsi suara belum siap atau sedang penuh. Gunakan ketik/dikte teks.".into(),
    ))
}

async fn call_groq_whisper(
    api_key: &str,
    audio_bytes: &Bytes,
    file_name: &str,
    mime_type: &str,
) -> Result<String, i64> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|_| 0i64)?;
    let part = Part::bytes(audio_bytes.to_vec())
        .file_name(file_name.to_string())
        .mime_str(mime_type)
        .unwrap_or_else(|_| Part::bytes(audio_bytes.to_vec()).file_name(file_name.to_string()));
    let form = Form::new()
        .part("file", part)
        .text("model", "whisper-large-v3-turbo")
        .text("prompt", COFFEE_WHISPER_PROMPT)
        .text("temperature", "0");

    let resp = client
        .post("https://api.groq.com/openai/v1/audio/transcriptions")
        .bearer_auth(api_key)
        .multipart(form)
        .send()
        .await
        .map_err(|e| {
            warn!(error = %e, "Groq Whisper request error");
            30i64
        })?;

    let status = resp.status();
    if !status.is_success() {
        let retry = resp
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(60);
        warn!(%status, "Groq Whisper returned non-200");
        return Err(if status.as_u16() == 429 || status.is_server_error() { retry } else { 0 });
    }
    let body: OpenAiWhisperResp = resp.json().await.map_err(|_| 0i64)?;
    Ok(body.text.unwrap_or_default())
}

async fn call_cf_whisper(account_id: &str, token: &str, audio_bytes: &Bytes) -> Result<String, i64> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|_| 0i64)?;
    let url = format!(
        "https://api.cloudflare.com/client/v4/accounts/{account_id}/ai/run/@cf/openai/whisper-large-v3-turbo"
    );
    let resp = client
        .post(url)
        .bearer_auth(token)
        .header("Content-Type", "application/octet-stream")
        .body(audio_bytes.clone())
        .send()
        .await
        .map_err(|_| 30i64)?;
    let status = resp.status();
    if !status.is_success() {
        return Err(if status.as_u16() == 429 || status.is_server_error() { 60 } else { 0 });
    }
    let body: CfResp = resp.json().await.map_err(|_| 0i64)?;
    Ok(body.result.and_then(|r| r.text).unwrap_or_default())
}
