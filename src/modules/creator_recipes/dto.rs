use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::modules::pro_studio::dto::{AuthorIdentityBadgeDto, ScaledRecipeDto};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PourStepInputDto {
    pub step_num: i16,
    pub title: String,
    pub start_sec: i32,
    pub end_sec: i32,
    pub pour_ml: f32,
    pub temp_c: Option<i16>,
    #[serde(default)]
    pub technique: String,
    #[serde(default)]
    pub instruction_id: String,
    #[serde(default)]
    pub tts_cue_text: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PublishCreatorRecipeDto {
    pub title: String,
    #[serde(default)]
    pub subtitle_tagline: String,
    pub method_id: String,
    pub method_display_name: String,
    #[serde(default = "default_archetype")]
    pub archetype: String,
    pub coffee_dose_g: f32,
    pub water_total_ml: f32,
    #[serde(default)]
    pub ice_grams: f32,
    pub primary_temp_c: i16,
    pub secondary_temp_c: Option<i16>,
    #[serde(default = "default_microns")]
    pub target_grind_microns: i32,
    #[serde(default = "default_grind_label")]
    pub grind_label: String,
    pub target_duration_sec: i32,
    #[serde(default)]
    pub pour_steps: Vec<PourStepInputDto>,
    #[serde(default)]
    pub recommended_roast_levels: Vec<String>,
    #[serde(default)]
    pub recommended_processes: Vec<String>,
    #[serde(default)]
    pub flavor_profile_notes: Vec<String>,
    pub flavor_radar_scores: Option<Value>,
    #[serde(default)]
    pub creator_story_notes: String,
    #[serde(default = "default_true")]
    pub share_to_social_coffee: bool,
    #[serde(default = "default_true")]
    pub publish_to_world_recipes: bool,
}

fn default_archetype() -> String {
    "POUR_OVER".into()
}
fn default_microns() -> i32 {
    650
}
fn default_grind_label() -> String {
    "Medium-Fine".into()
}
fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct RateCreatorRecipeDto {
    pub rating_stars: i16,
    pub tasting_comment: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WorldRecipeQuery {
    pub source: Option<String>,
    pub method_id: Option<String>,
    pub search: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WorldRecipeItemDto {
    pub id: Uuid,
    pub recipe_slug: String,
    pub recipe_version: i16,
    pub title: String,
    pub subtitle_tagline: String,
    pub method_id: String,
    pub method_display_name: String,
    pub archetype: String,
    pub coffee_dose_g: f32,
    pub water_total_ml: f32,
    pub ice_grams: f32,
    pub brew_ratio: f32,
    pub primary_temp_c: i16,
    pub secondary_temp_c: Option<i16>,
    pub target_grind_microns: i32,
    pub grind_label: String,
    pub target_duration_sec: i32,
    pub pour_steps_json: Value,
    pub recommended_roast_levels: Value,
    pub recommended_processes: Value,
    pub flavor_profile_notes: Value,
    pub creator_story_notes: String,
    pub publication_status: String,
    pub is_creator_brew_verified: bool,
    pub verified_brews_count: i64,
    pub ratings_count: i32,
    pub avg_taste_rating: f32,
    pub wilson_promotion_score: f64,
    pub creator_user_id: Uuid,
    pub creator_username: String,
    pub creator_display_name: String,
    pub creator_badge: AuthorIdentityBadgeDto,
    pub scaled_preview: Option<ScaledRecipeDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreatorMyRecipesResponseDto {
    pub total_published: i32,
    pub total_verified_brews: i64,
    pub total_creator_exp: i64,
    pub recipes: Vec<WorldRecipeItemDto>,
}
