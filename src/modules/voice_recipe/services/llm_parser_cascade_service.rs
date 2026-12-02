use std::time::Instant;

use secrecy::ExposeSecret;
use serde::de::DeserializeOwned;

use crate::{
    core::AppState,
    modules::voice_recipe::{
        dto::{RawLlmRecipeOutput, VoiceSearchIntentDto},
        services::{
            deterministic_voice_fallback::{
                build_deterministic_recipe_output, build_deterministic_search_intent,
            },
            llm_provider_clients::{call_cf_llama_json, call_gemini_json, call_groq_chat_json},
            provider_circuit_breaker::{is_provider_open, trip_provider_cooldown},
        },
    },
};

pub struct LlmCascadeOutput<T> {
    pub data: T,
    pub provider_enum: &'static str,
    pub provider_label: String,
    pub fallback_triggered: bool,
    pub latency_ms: i32,
}

const RECIPE_SYSTEM_PROMPT: &str = r#"You are a strict coffee brewing recipe extractor for Indonesian/English transcripts. Output JSON matching keys: title, method_id (one of hario_v60,kalita_wave,aeropress,origami,chemex,clever_dripper,french_press,japanese_iced,vietnam_drip,moka_pot,espresso,cold_brew,syphon,hario_switch,turkish_cezve), bean_name, bean_origin, bean_process, tasting_notes (array), coffee_dose_g (number), declared_ratio (number e.g. 15), water_total_ml (number), ice_grams (number), primary_temp_c (int), target_grind_microns (int), grind_label, target_duration_sec (int), pour_steps ([{stage_name,water_input_type:"added"|"target_cumulative"|"none",value_gram,start_sec,end_sec,duration_sec,technique,instruction_id}]), notes, assumed_fields (array of guessed field names). Use "target_cumulative" for phrases like "sampai 225g", and "added" for "tambah 100g". Keep Indonesian instructions concise."#;

const SEARCH_SYSTEM_PROMPT: &str = r#"You extract coffee recipe search/analysis intent from Indonesian/English voice commands into strict JSON keys: intent_type ("SEARCH_AND_ANALYZE"), cleaned_transcript (string), dominant_flavor ("ASAM"|"MANIS"|"BODY_TEBAL"|"CLEAN_FLORAL"|null), bean_keywords (array of lowercase strings), process_keywords (array), method_keywords (array), temp_preference ("ICED"|"HOT"|null), strength ("LIGHT"|"MEDIUM"|"STRONG"|null), max_duration_sec (int|null), summary_id (short Indonesian summary)."#;

pub async fn parse_recipe_cascade(state: &AppState, transcript: &str) -> LlmCascadeOutput<RawLlmRecipeOutput> {
    if let Some(res) = run_json_cascade::<RawLlmRecipeOutput>(state, RECIPE_SYSTEM_PROMPT, transcript).await {
        return res;
    }
    LlmCascadeOutput {
        data: build_deterministic_recipe_output(transcript),
        provider_enum: "LOCAL_DETERMINISTIC",
        provider_label: "Rust Deterministic Fallback".into(),
        fallback_triggered: true,
        latency_ms: 1,
    }
}

pub async fn parse_search_intent_cascade(state: &AppState, transcript: &str) -> LlmCascadeOutput<VoiceSearchIntentDto> {
    if let Some(mut res) = run_json_cascade::<VoiceSearchIntentDto>(state, SEARCH_SYSTEM_PROMPT, transcript).await {
        if res.data.cleaned_transcript.trim().is_empty() {
            res.data.cleaned_transcript = transcript.to_string();
        }
        return res;
    }
    LlmCascadeOutput {
        data: build_deterministic_search_intent(transcript),
        provider_enum: "LOCAL_DETERMINISTIC",
        provider_label: "Rust Local Intent Analyzer".into(),
        fallback_triggered: true,
        latency_ms: 1,
    }
}

async fn run_json_cascade<T: DeserializeOwned>(
    state: &AppState,
    system_prompt: &str,
    transcript: &str,
) -> Option<LlmCascadeOutput<T>> {
    let mut fallback = false;
    if let Some(gem_key) = state.config.gemini_api_key.as_ref() {
        if !is_provider_open(state, "llm:gemini").await {
            let t0 = Instant::now();
            match call_gemini_json::<T>(gem_key.expose_secret(), &state.config.gemini_voice_model, system_prompt, transcript).await {
                Ok(parsed) => {
                    return Some(LlmCascadeOutput {
                        data: parsed,
                        provider_enum: "GEMINI_FLASH_LITE",
                        provider_label: format!("Gemini {}", state.config.gemini_voice_model),
                        fallback_triggered: false,
                        latency_ms: t0.elapsed().as_millis() as i32,
                    });
                }
                Err(cooldown) => {
                    fallback = true;
                    if cooldown > 0 { trip_provider_cooldown(state, "llm:gemini", cooldown).await; }
                }
            }
        } else {
            fallback = true;
        }
    }

    if let Some(groq_key) = state.config.groq_api_key.as_ref() {
        if !is_provider_open(state, "llm:groq").await {
            let t0 = Instant::now();
            match call_groq_chat_json::<T>(groq_key.expose_secret(), &state.config.groq_voice_llm_model, system_prompt, transcript).await {
                Ok(parsed) => {
                    return Some(LlmCascadeOutput {
                        data: parsed,
                        provider_enum: "GROQ_OSS_QWEN",
                        provider_label: format!("Groq {}", state.config.groq_voice_llm_model),
                        fallback_triggered: fallback,
                        latency_ms: t0.elapsed().as_millis() as i32,
                    });
                }
                Err(cooldown) => {
                    fallback = true;
                    if cooldown > 0 { trip_provider_cooldown(state, "llm:groq", cooldown).await; }
                }
            }
        } else {
            fallback = true;
        }
    }

    if let (Some(cf_acc), Some(cf_tok)) = (state.config.cf_account_id.as_deref(), state.config.cf_api_token.as_ref()) {
        if !is_provider_open(state, "llm:cloudflare").await {
            let t0 = Instant::now();
            if let Ok(parsed) = call_cf_llama_json::<T>(cf_acc, cf_tok.expose_secret(), system_prompt, transcript).await {
                return Some(LlmCascadeOutput {
                    data: parsed,
                    provider_enum: "CLOUDFLARE_LLAMA_FP8",
                    provider_label: "Cloudflare Llama 3.1 8B".into(),
                    fallback_triggered: fallback,
                    latency_ms: t0.elapsed().as_millis() as i32,
                });
            }
        }
    }
    None
}
