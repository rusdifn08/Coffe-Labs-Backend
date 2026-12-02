use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawVoicePourStep {
    #[serde(default)]
    pub stage_name: String,
    #[serde(default = "default_input_type")]
    pub water_input_type: String,
    #[serde(default)]
    pub value_gram: f32,
    pub start_sec: Option<i32>,
    pub end_sec: Option<i32>,
    pub duration_sec: Option<i32>,
    #[serde(default)]
    pub technique: String,
    #[serde(default)]
    pub instruction_id: String,
}

fn default_input_type() -> String {
    "added".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawLlmRecipeOutput {
    pub title: Option<String>,
    pub method_id: Option<String>,
    pub bean_name: Option<String>,
    pub bean_origin: Option<String>,
    pub bean_process: Option<String>,
    #[serde(default)]
    pub tasting_notes: Vec<String>,
    pub coffee_dose_g: Option<f32>,
    pub declared_ratio: Option<f32>,
    pub water_total_ml: Option<f32>,
    pub ice_grams: Option<f32>,
    pub primary_temp_c: Option<i16>,
    pub target_grind_microns: Option<i32>,
    pub grind_label: Option<String>,
    pub target_duration_sec: Option<i32>,
    #[serde(default)]
    pub pour_steps: Vec<RawVoicePourStep>,
    pub notes: Option<String>,
    #[serde(default)]
    pub assumed_fields: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NormalizedVoicePourStep {
    pub step_num: i32,
    pub title: String,
    pub start_sec: i32,
    pub end_sec: i32,
    pub duration_sec: i32,
    pub pour_ml: f32,
    pub cumulative_ml: f32,
    pub technique: String,
    pub instruction_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceRecipeDraftDto {
    pub source_voice_log_id: Option<Uuid>,
    pub cleaned_transcript: String,
    pub title: String,
    pub method_id: String,
    pub method_display_name: String,
    pub archetype: String,
    pub bean_name: String,
    pub bean_origin: String,
    pub bean_process: String,
    pub tasting_notes: Vec<String>,
    pub coffee_dose_g: f32,
    pub water_total_ml: f32,
    pub ice_grams: f32,
    pub brew_ratio: f32,
    pub primary_temp_c: i16,
    pub target_grind_microns: i32,
    pub grind_label: String,
    pub target_duration_sec: i32,
    pub pour_steps: Vec<NormalizedVoicePourStep>,
    pub notes: String,
    pub assumed_fields: Vec<String>,
    pub math_corrections_applied: Vec<String>,
    pub translated_grinder_pill: Option<String>,
    pub stt_provider: String,
    pub llm_provider: String,
    pub total_latency_ms: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VoiceSearchIntentDto {
    pub intent_type: String,
    pub cleaned_transcript: String,
    pub dominant_flavor: Option<String>,
    #[serde(default)]
    pub bean_keywords: Vec<String>,
    #[serde(default)]
    pub process_keywords: Vec<String>,
    #[serde(default)]
    pub method_keywords: Vec<String>,
    pub temp_preference: Option<String>,
    pub strength: Option<String>,
    pub max_duration_sec: Option<i32>,
    pub summary_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceQuotaDto {
    pub tier: String,
    pub daily_limit: i32,
    pub used_today: i32,
    pub remaining_today: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceCommandResponseDto {
    pub mode: String,
    pub cleaned_transcript: String,
    pub draft: Option<VoiceRecipeDraftDto>,
    pub search_intent: Option<VoiceSearchIntentDto>,
    pub quota: VoiceQuotaDto,
    pub stt_provider: String,
    pub llm_provider: String,
    pub total_latency_ms: i32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VoiceTextParseRequest {
    pub transcript: String,
    pub mode: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SavePersonalRecipeDto {
    pub source_voice_log_id: Option<Uuid>,
    pub title: String,
    pub method_id: String,
    pub method_display_name: String,
    pub archetype: Option<String>,
    pub bean_name: Option<String>,
    pub bean_origin: Option<String>,
    pub bean_process: Option<String>,
    pub coffee_dose_g: f32,
    pub water_total_ml: f32,
    pub ice_grams: Option<f32>,
    pub brew_ratio: f32,
    pub primary_temp_c: i16,
    pub target_grind_microns: Option<i32>,
    pub grind_label: Option<String>,
    pub target_duration_sec: i32,
    pub pour_steps: Vec<NormalizedVoicePourStep>,
    pub notes: Option<String>,
    pub was_edited_by_user: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PersonalRecipeItemDto {
    pub id: Uuid,
    pub title: String,
    pub method_id: String,
    pub method_display_name: String,
    pub bean_name: Option<String>,
    pub coffee_dose_g: f32,
    pub water_total_ml: f32,
    pub brew_ratio: f32,
    pub primary_temp_c: i16,
    pub target_duration_sec: i32,
    pub created_at: DateTime<Utc>,
}
