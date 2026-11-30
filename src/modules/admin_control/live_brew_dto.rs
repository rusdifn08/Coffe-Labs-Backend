use serde::{Deserialize, Serialize};

use crate::modules::admin_control::models::LiveBrewAccessConfigRow;

pub fn normalize_live_brew_tier(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "free" | "trial" | "all" => Some("free"),
        "pro" => Some("pro"),
        "business" | "bisnis" => Some("business"),
        "admin" => Some("admin"),
        _ => None,
    }
}

pub fn user_tier_rank(role: &str, tier: &str) -> u8 {
    if role.trim().eq_ignore_ascii_case("admin") {
        return 4;
    }
    match tier.trim().to_ascii_lowercase().as_str() {
        "business" | "bisnis" => 3,
        "pro" => 2,
        _ => 1,
    }
}

pub fn required_tier_rank(min_tier: &str) -> u8 {
    match min_tier.trim().to_ascii_lowercase().as_str() {
        "admin" => 4,
        "business" | "bisnis" => 3,
        "pro" => 2,
        _ => 1,
    }
}

pub fn required_tier_display(min_tier: &str) -> &'static str {
    match min_tier.trim().to_ascii_lowercase().as_str() {
        "admin" => "Admin",
        "business" | "bisnis" => "Business",
        "pro" => "Pro",
        _ => "Free",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveBrewAccessConfigDto {
    pub is_live_brew_enabled: bool,
    pub broadcast_min_tier: String,
    pub table_qr_studio_min_tier: String,
    pub allow_public_viewer_without_login: bool,
    pub allow_world_recipe_live_brew: bool,
    pub max_seats_free: i32,
    pub max_seats_pro: i32,
    pub max_seats_business: i32,
    pub max_active_sessions_per_user: i32,
    #[serde(default)]
    pub custom_upsell_message: String,
}

impl Default for LiveBrewAccessConfigDto {
    fn default() -> Self {
        Self {
            is_live_brew_enabled: true,
            broadcast_min_tier: "free".to_string(),
            table_qr_studio_min_tier: "business".to_string(),
            allow_public_viewer_without_login: true,
            allow_world_recipe_live_brew: true,
            max_seats_free: 4,
            max_seats_pro: 15,
            max_seats_business: 100,
            max_active_sessions_per_user: 3,
            custom_upsell_message: String::new(),
        }
    }
}

impl LiveBrewAccessConfigDto {
    pub fn can_access_broadcast(&self, role: &str, tier: &str) -> bool {
        if role.trim().eq_ignore_ascii_case("admin") {
            return true;
        }
        if !self.is_live_brew_enabled {
            return false;
        }
        user_tier_rank(role, tier) >= required_tier_rank(&self.broadcast_min_tier)
    }

    pub fn can_access_table_studio(&self, role: &str, tier: &str) -> bool {
        if role.trim().eq_ignore_ascii_case("admin") {
            return true;
        }
        if !self.is_live_brew_enabled {
            return false;
        }
        user_tier_rank(role, tier) >= required_tier_rank(&self.table_qr_studio_min_tier)
    }

    pub fn max_seats_for(&self, role: &str, tier: &str) -> i32 {
        match user_tier_rank(role, tier) {
            4 => 500,
            3 => self.max_seats_business.clamp(1, 500),
            2 => self.max_seats_pro.clamp(1, 500),
            _ => self.max_seats_free.clamp(1, 500),
        }
    }
}

impl From<LiveBrewAccessConfigRow> for LiveBrewAccessConfigDto {
    fn from(r: LiveBrewAccessConfigRow) -> Self {
        Self {
            is_live_brew_enabled: r.is_live_brew_enabled,
            broadcast_min_tier: normalize_live_brew_tier(&r.broadcast_min_tier)
                .unwrap_or("free")
                .to_string(),
            table_qr_studio_min_tier: normalize_live_brew_tier(&r.table_qr_studio_min_tier)
                .unwrap_or("business")
                .to_string(),
            allow_public_viewer_without_login: r.allow_public_viewer_without_login,
            allow_world_recipe_live_brew: r.allow_world_recipe_live_brew,
            max_seats_free: r.max_seats_free.clamp(1, 500),
            max_seats_pro: r.max_seats_pro.clamp(1, 500),
            max_seats_business: r.max_seats_business.clamp(1, 500),
            max_active_sessions_per_user: r.max_active_sessions_per_user.clamp(1, 50),
            custom_upsell_message: r.custom_upsell_message,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateLiveBrewConfigDto {
    pub is_live_brew_enabled: Option<bool>,
    pub broadcast_min_tier: String,
    pub table_qr_studio_min_tier: String,
    pub allow_public_viewer_without_login: Option<bool>,
    pub allow_world_recipe_live_brew: Option<bool>,
    pub max_seats_free: Option<i32>,
    pub max_seats_pro: Option<i32>,
    pub max_seats_business: Option<i32>,
    pub max_active_sessions_per_user: Option<i32>,
    pub custom_upsell_message: Option<String>,
    pub reason_note: Option<String>,
}
