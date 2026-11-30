-- Business Radar Priority Manager: Cafe Radar & Beans Radar 5-10 km Priority Boost Engine

-- 1. Extend `coffee_radar_places` for Verified Business Priority Listings
ALTER TABLE coffee_radar_places
    ADD COLUMN IF NOT EXISTS owner_business_user_id UUID UNIQUE REFERENCES users(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS is_business_priority BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS priority_boost_radius_km REAL NOT NULL DEFAULT 7.0
        CHECK (priority_boost_radius_km BETWEEN 5.0 AND 10.0),
    ADD COLUMN IF NOT EXISTS enable_cafe_radar_priority BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN IF NOT EXISTS enable_beans_radar_priority BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS priority_badge_label VARCHAR(40) NOT NULL DEFAULT 'Rekomendasi',
    ADD COLUMN IF NOT EXISTS logo_url TEXT,
    ADD COLUMN IF NOT EXISTS logo_cloudinary_public_id TEXT,
    ADD COLUMN IF NOT EXISTS logo_blurhash VARCHAR(40),
    ADD COLUMN IF NOT EXISTS gallery_photos_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN IF NOT EXISTS featured_menus_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN IF NOT EXISTS highlights_tags_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN IF NOT EXISTS custom_tagline VARCHAR(140),
    ADD COLUMN IF NOT EXISTS app_visitor_promo_text VARCHAR(140),
    ADD COLUMN IF NOT EXISTS google_review_place_id VARCHAR(120),
    ADD COLUMN IF NOT EXISTS description_about TEXT NOT NULL DEFAULT '';

CREATE INDEX IF NOT EXISTS idx_radar_places_business_priority
    ON coffee_radar_places (is_business_priority, priority_boost_radius_km)
    WHERE is_active = TRUE AND is_business_priority = TRUE;

-- 2. Daily ROI Analytics Table
CREATE TABLE IF NOT EXISTS business_radar_daily_analytics (
    place_id UUID NOT NULL REFERENCES coffee_radar_places(id) ON DELETE CASCADE,
    stat_date DATE NOT NULL,
    impressions_count INT NOT NULL DEFAULT 0,
    detail_clicks_count INT NOT NULL DEFAULT 0,
    route_clicks_count INT NOT NULL DEFAULT 0,
    whatsapp_clicks_count INT NOT NULL DEFAULT 0,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (place_id, stat_date)
);

-- 3. Register feature in Admin Control Plane (`toolkit_feature_controls`)
INSERT INTO toolkit_feature_controls
    (feature_key, display_name, group_section, route_prefix, api_path_prefixes, display_order)
VALUES
    ('BUSINESS_RADAR_MANAGER', 'Atur Cafe & Beans Radar', 'BISNIS_KAFE', '/toolkit/business-radar-manager', '["/api/v1/business-radar"]'::jsonb, 17)
ON CONFLICT (feature_key) DO NOTHING;
