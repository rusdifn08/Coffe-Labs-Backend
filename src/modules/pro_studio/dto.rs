use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthorIdentityBadgeDto {
    pub user_id: Uuid,
    pub display_tier: String,
    pub verified_kind: String,
    pub verified_color_hex: String,
    pub avatar_frame_kind: String,
    pub custom_barista_title: Option<String>,
    pub custom_title_icon: String,
    pub custom_title_color_hex: Option<String>,
    pub profile_theme: String,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub bio: String,
    pub social_links_json: Value,
    pub showcase_gear_json: Value,
    pub show_gear_on_profile: bool,
    pub creator_total_world_recipes: i32,
    pub creator_total_recipe_brews: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateProProfileDto {
    pub custom_barista_title: Option<String>,
    pub custom_title_icon: Option<String>,
    pub custom_title_color_hex: Option<String>,
    pub profile_theme: Option<String>,
    pub bio: Option<String>,
    pub avatar_url: Option<String>,
    pub avatar_cloudinary_public_id: Option<String>,
    pub avatar_blurhash: Option<String>,
    pub banner_url: Option<String>,
    pub banner_cloudinary_public_id: Option<String>,
    pub banner_blurhash: Option<String>,
    pub social_links_json: Option<Value>,
    pub showcase_gear_json: Option<Value>,
    pub show_gear_on_profile: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SignProMediaRequest {
    pub asset_kind: String,
    pub size_bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct GrinderCatalogDto {
    pub grinder_code: String,
    pub brand_name: String,
    pub model_name: String,
    pub burr_type: String,
    pub microns_per_click: f32,
    pub zero_burr_offset_microns: f32,
    pub min_clicks: f32,
    pub max_clicks: f32,
    pub click_step: f32,
    pub display_unit: String,
    pub is_popular: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProBaristaLabSettingsDto {
    pub active_grinder_code: Option<String>,
    pub custom_grinder_name: Option<String>,
    pub custom_microns_per_click: Option<f32>,
    pub user_zero_click_offset: f32,
    pub owned_gear_vault_json: Value,
    pub auto_scale_world_recipes: bool,
    pub preferred_coffee_dose_g: f32,
    pub preferred_brew_ratio: f32,
    pub flavor_bias_mode: String,
    pub water_profile_preset: String,
    pub custom_water_gh_ppm: i16,
    pub custom_water_kh_ppm: i16,
    pub tts_voice_enabled: bool,
    pub tts_language_mode: String,
    pub tts_pre_alert_lead_sec: i16,
    pub tts_speech_rate: f32,
    pub tts_voice_pitch: f32,
    pub ambient_brew_soundscape: String,
}

impl Default for ProBaristaLabSettingsDto {
    fn default() -> Self {
        Self {
            active_grinder_code: Some("COMANDANTE_C40_STD".into()),
            custom_grinder_name: None,
            custom_microns_per_click: None,
            user_zero_click_offset: 0.0,
            owned_gear_vault_json: Value::Array(Vec::new()),
            auto_scale_world_recipes: true,
            preferred_coffee_dose_g: 15.0,
            preferred_brew_ratio: 15.0,
            flavor_bias_mode: "BALANCED".into(),
            water_profile_preset: "SCA_BALANCED".into(),
            custom_water_gh_ppm: 70,
            custom_water_kh_ppm: 35,
            tts_voice_enabled: true,
            tts_language_mode: "id-ID".into(),
            tts_pre_alert_lead_sec: 5,
            tts_speech_rate: 1.0,
            tts_voice_pitch: 1.0,
            ambient_brew_soundscape: "NONE".into(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateProBaristaLabDto {
    pub active_grinder_code: Option<String>,
    pub custom_grinder_name: Option<String>,
    pub custom_microns_per_click: Option<f32>,
    pub user_zero_click_offset: Option<f32>,
    pub owned_gear_vault_json: Option<Value>,
    pub auto_scale_world_recipes: Option<bool>,
    pub preferred_coffee_dose_g: Option<f32>,
    pub preferred_brew_ratio: Option<f32>,
    pub flavor_bias_mode: Option<String>,
    pub water_profile_preset: Option<String>,
    pub custom_water_gh_ppm: Option<i16>,
    pub custom_water_kh_ppm: Option<i16>,
    pub tts_voice_enabled: Option<bool>,
    pub tts_language_mode: Option<String>,
    pub tts_pre_alert_lead_sec: Option<i16>,
    pub tts_speech_rate: Option<f32>,
    pub tts_voice_pitch: Option<f32>,
    pub ambient_brew_soundscape: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslatedGrindDto {
    pub grinder_label: String,
    pub target_microns: i32,
    pub setting_value: f32,
    pub display_unit: String,
    pub formatted_pill: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScalePourStepInput {
    pub step_num: i16,
    pub title: String,
    pub start_sec: i32,
    pub end_sec: i32,
    pub pour_ml: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScaledRecipeDto {
    pub orig_dose_g: f32,
    pub target_dose_g: f32,
    pub scale_factor_lambda: f32,
    pub scaled_water_ml: f32,
    pub scaled_temp_c: i16,
    pub scaled_grind_microns: i32,
    pub scaled_duration_sec: i32,
    pub translated_grind: Option<TranslatedGrindDto>,
    pub scaled_steps: Vec<ScalePourStepInput>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScalePreviewRequestDto {
    pub orig_dose_g: f32,
    pub orig_water_ml: f32,
    pub orig_temp_c: i16,
    pub orig_grind_microns: i32,
    pub orig_duration_sec: i32,
    pub target_dose_g: Option<f32>,
    #[serde(default)]
    pub steps: Vec<ScalePourStepInput>,
}
