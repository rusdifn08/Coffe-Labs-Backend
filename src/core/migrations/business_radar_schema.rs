/// Skema NeonDB Business Radar Priority Manager (5-10 km boost, JSONB media/menus, & ROI analytics).
pub fn statements() -> &'static [&'static str] {
    &[
        "ALTER TABLE coffee_radar_places ADD COLUMN IF NOT EXISTS owner_business_user_id UUID UNIQUE REFERENCES users(id) ON DELETE SET NULL",
        "ALTER TABLE coffee_radar_places ADD COLUMN IF NOT EXISTS is_business_priority BOOLEAN NOT NULL DEFAULT FALSE",
        "ALTER TABLE coffee_radar_places ADD COLUMN IF NOT EXISTS priority_boost_radius_km REAL NOT NULL DEFAULT 7.0",
        r#"DO $$
        BEGIN
            IF NOT EXISTS (
                SELECT 1 FROM pg_constraint WHERE conname = 'chk_radar_priority_boost_radius_km'
            ) THEN
                ALTER TABLE coffee_radar_places
                    ADD CONSTRAINT chk_radar_priority_boost_radius_km
                    CHECK (priority_boost_radius_km BETWEEN 5.0 AND 10.0);
            END IF;
        END $$"#,
        "ALTER TABLE coffee_radar_places ADD COLUMN IF NOT EXISTS enable_cafe_radar_priority BOOLEAN NOT NULL DEFAULT TRUE",
        "ALTER TABLE coffee_radar_places ADD COLUMN IF NOT EXISTS enable_beans_radar_priority BOOLEAN NOT NULL DEFAULT FALSE",
        "ALTER TABLE coffee_radar_places ADD COLUMN IF NOT EXISTS priority_badge_label VARCHAR(40) NOT NULL DEFAULT 'Rekomendasi'",
        "ALTER TABLE coffee_radar_places ADD COLUMN IF NOT EXISTS logo_url TEXT",
        "ALTER TABLE coffee_radar_places ADD COLUMN IF NOT EXISTS logo_cloudinary_public_id TEXT",
        "ALTER TABLE coffee_radar_places ADD COLUMN IF NOT EXISTS logo_blurhash VARCHAR(40)",
        "ALTER TABLE coffee_radar_places ADD COLUMN IF NOT EXISTS gallery_photos_json JSONB NOT NULL DEFAULT '[]'::jsonb",
        "ALTER TABLE coffee_radar_places ADD COLUMN IF NOT EXISTS featured_menus_json JSONB NOT NULL DEFAULT '[]'::jsonb",
        "ALTER TABLE coffee_radar_places ADD COLUMN IF NOT EXISTS highlights_tags_json JSONB NOT NULL DEFAULT '[]'::jsonb",
        "ALTER TABLE coffee_radar_places ADD COLUMN IF NOT EXISTS custom_tagline VARCHAR(140)",
        "ALTER TABLE coffee_radar_places ADD COLUMN IF NOT EXISTS app_visitor_promo_text VARCHAR(140)",
        "ALTER TABLE coffee_radar_places ADD COLUMN IF NOT EXISTS google_review_place_id VARCHAR(120)",
        "ALTER TABLE coffee_radar_places ADD COLUMN IF NOT EXISTS description_about TEXT NOT NULL DEFAULT ''",
        "CREATE INDEX IF NOT EXISTS idx_radar_places_business_priority ON coffee_radar_places (is_business_priority, priority_boost_radius_km) WHERE is_active = TRUE AND is_business_priority = TRUE",
        r#"CREATE TABLE IF NOT EXISTS business_radar_daily_analytics (
            place_id UUID NOT NULL REFERENCES coffee_radar_places(id) ON DELETE CASCADE,
            stat_date DATE NOT NULL,
            impressions_count INT NOT NULL DEFAULT 0,
            detail_clicks_count INT NOT NULL DEFAULT 0,
            route_clicks_count INT NOT NULL DEFAULT 0,
            whatsapp_clicks_count INT NOT NULL DEFAULT 0,
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            PRIMARY KEY (place_id, stat_date)
        )"#,
        r#"INSERT INTO toolkit_feature_controls
            (feature_key, display_name, group_section, route_prefix, api_path_prefixes, display_order)
        VALUES
            ('BUSINESS_RADAR_MANAGER', 'Atur Cafe & Beans Radar', 'BISNIS_KAFE', '/toolkit/business-radar-manager', '["/api/v1/business-radar"]'::jsonb, 17)
        ON CONFLICT (feature_key) DO NOTHING"#,
    ]
}
