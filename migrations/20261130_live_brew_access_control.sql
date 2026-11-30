-- ============================================================================
-- Migration: Live Brew Dynamic Tier Access Control (Free / Pro / Business / Admin)
-- Date: 2026-11-30
-- ============================================================================

CREATE TABLE IF NOT EXISTS live_brew_access_config (
    config_id SMALLINT PRIMARY KEY DEFAULT 1 CHECK (config_id = 1),
    is_live_brew_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    broadcast_min_tier VARCHAR(20) NOT NULL DEFAULT 'free',
    table_qr_studio_min_tier VARCHAR(20) NOT NULL DEFAULT 'business',
    allow_public_viewer_without_login BOOLEAN NOT NULL DEFAULT TRUE,
    allow_world_recipe_live_brew BOOLEAN NOT NULL DEFAULT TRUE,
    max_seats_free INT NOT NULL DEFAULT 4,
    max_seats_pro INT NOT NULL DEFAULT 15,
    max_seats_business INT NOT NULL DEFAULT 100,
    max_active_sessions_per_user INT NOT NULL DEFAULT 3,
    custom_upsell_message TEXT NOT NULL DEFAULT '',
    updated_by_admin_id UUID REFERENCES users(id) ON DELETE SET NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

INSERT INTO live_brew_access_config (config_id)
VALUES (1)
ON CONFLICT (config_id) DO NOTHING;

UPDATE toolkit_feature_controls
SET api_path_prefixes = '["/api/v1/livebrew", "/api/v1/live-brew"]'::jsonb
WHERE feature_key = 'LIVE_BREW_QR';
