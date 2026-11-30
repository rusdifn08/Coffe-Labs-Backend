pub fn statements() -> &'static [&'static str] {
    &[
        r#"DO $$
        BEGIN
            IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'profile_theme_preset') THEN
                CREATE TYPE profile_theme_preset AS ENUM (
                    'STANDARD_CREAM',
                    'SAPPHIRE_CLASSIC',
                    'ESPRESSO_NOIR',
                    'MATCHA_CREAM',
                    'TERRACOTTA_ROAST',
                    'GOLD_OBSIDIAN_BRAND',
                    'ROYAL_ROASTERY_EMERALD',
                    'CUSTOM_PHOTO_BANNER'
                );
            END IF;
            IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'creator_recipe_publication_status') THEN
                CREATE TYPE creator_recipe_publication_status AS ENUM (
                    'PRIVATE_DRAFT',
                    'SOCIAL_ONLY',
                    'WORLD_COMMUNITY_PUBLISHED',
                    'WORLD_FEATURED_SPOTLIGHT',
                    'ARCHIVED'
                );
            END IF;
        END
        $$"#,
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS subscription_expires_at TIMESTAMPTZ",
        r#"ALTER TABLE user_profile_projections
            ADD COLUMN IF NOT EXISTS custom_barista_title VARCHAR(40),
            ADD COLUMN IF NOT EXISTS custom_title_icon VARCHAR(24) NOT NULL DEFAULT 'sparkles',
            ADD COLUMN IF NOT EXISTS custom_title_color_hex VARCHAR(10),
            ADD COLUMN IF NOT EXISTS profile_theme profile_theme_preset NOT NULL DEFAULT 'STANDARD_CREAM',
            ADD COLUMN IF NOT EXISTS avatar_cloudinary_public_id TEXT,
            ADD COLUMN IF NOT EXISTS avatar_blurhash VARCHAR(40),
            ADD COLUMN IF NOT EXISTS banner_cloudinary_public_id TEXT,
            ADD COLUMN IF NOT EXISTS banner_blurhash VARCHAR(40),
            ADD COLUMN IF NOT EXISTS social_links_json JSONB NOT NULL DEFAULT '{}'::jsonb,
            ADD COLUMN IF NOT EXISTS showcase_gear_json JSONB NOT NULL DEFAULT '[]'::jsonb,
            ADD COLUMN IF NOT EXISTS show_gear_on_profile BOOLEAN NOT NULL DEFAULT TRUE,
            ADD COLUMN IF NOT EXISTS creator_total_world_recipes INT NOT NULL DEFAULT 0,
            ADD COLUMN IF NOT EXISTS creator_total_recipe_brews BIGINT NOT NULL DEFAULT 0"#,
        r#"CREATE TABLE IF NOT EXISTS creator_world_recipes (
            id UUID PRIMARY KEY,
            creator_user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            creator_tier_snapshot VARCHAR(20) NOT NULL DEFAULT 'Pro',
            linked_roastery_id UUID REFERENCES coffee_roasteries(id) ON DELETE SET NULL,
            recipe_slug VARCHAR(160) NOT NULL UNIQUE,
            recipe_version SMALLINT NOT NULL DEFAULT 1,
            title VARCHAR(140) NOT NULL,
            subtitle_tagline VARCHAR(200) NOT NULL DEFAULT '',
            method_id VARCHAR(50) NOT NULL,
            method_display_name VARCHAR(80) NOT NULL,
            archetype VARCHAR(30) NOT NULL DEFAULT 'POUR_OVER',
            coffee_dose_g REAL NOT NULL CHECK (coffee_dose_g BETWEEN 5.0 AND 250.0),
            water_total_ml REAL NOT NULL CHECK (water_total_ml BETWEEN 15.0 AND 3000.0),
            ice_grams REAL NOT NULL DEFAULT 0.0,
            brew_ratio REAL NOT NULL,
            primary_temp_c SMALLINT NOT NULL CHECK (primary_temp_c BETWEEN 4 AND 100),
            secondary_temp_c SMALLINT CHECK (secondary_temp_c IS NULL OR secondary_temp_c BETWEEN 4 AND 100),
            target_grind_microns INT NOT NULL DEFAULT 650 CHECK (target_grind_microns BETWEEN 150 AND 1800),
            grind_label VARCHAR(40) NOT NULL DEFAULT 'Medium-Fine',
            target_duration_sec INT NOT NULL CHECK (target_duration_sec BETWEEN 15 AND 86400),
            pour_steps_json JSONB NOT NULL DEFAULT '[]'::jsonb,
            recommended_roast_levels JSONB NOT NULL DEFAULT '["Light","Medium"]'::jsonb,
            recommended_processes JSONB NOT NULL DEFAULT '["Washed","Natural","Wine"]'::jsonb,
            flavor_profile_notes JSONB NOT NULL DEFAULT '[]'::jsonb,
            flavor_radar_scores JSONB NOT NULL DEFAULT '{"sweetness":4,"acidity":4,"body":3,"clarity":4,"aroma":4}'::jsonb,
            creator_story_notes TEXT NOT NULL DEFAULT '',
            cover_image_url TEXT,
            cover_blurhash VARCHAR(40),
            publication_status creator_recipe_publication_status NOT NULL DEFAULT 'WORLD_COMMUNITY_PUBLISHED',
            is_creator_brew_verified BOOLEAN NOT NULL DEFAULT FALSE,
            linked_social_thread_id UUID REFERENCES social_threads(id) ON DELETE SET NULL,
            verified_brews_count BIGINT NOT NULL DEFAULT 0,
            bookmarks_count INT NOT NULL DEFAULT 0,
            likes_count INT NOT NULL DEFAULT 0,
            ratings_count INT NOT NULL DEFAULT 0,
            avg_taste_rating REAL NOT NULL DEFAULT 0.0,
            wilson_promotion_score DOUBLE PRECISION NOT NULL DEFAULT 0.0,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )"#,
        "CREATE INDEX IF NOT EXISTS idx_creator_world_recipes_public_rank ON creator_world_recipes (publication_status, method_id, wilson_promotion_score DESC, verified_brews_count DESC) WHERE publication_status IN ('WORLD_COMMUNITY_PUBLISHED', 'WORLD_FEATURED_SPOTLIGHT')",
        "CREATE INDEX IF NOT EXISTS idx_creator_world_recipes_creator ON creator_world_recipes (creator_user_id, created_at DESC)",
        "CREATE INDEX IF NOT EXISTS idx_creator_world_recipes_title_trgm ON creator_world_recipes USING GIN (title gin_trgm_ops)",
        r#"CREATE TABLE IF NOT EXISTS creator_recipe_verified_ratings (
            recipe_id UUID NOT NULL REFERENCES creator_world_recipes(id) ON DELETE CASCADE,
            user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            rating_stars SMALLINT NOT NULL CHECK (rating_stars BETWEEN 1 AND 5),
            tasting_comment VARCHAR(280),
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            PRIMARY KEY (recipe_id, user_id)
        )"#,
        r#"CREATE TABLE IF NOT EXISTS grinder_calibration_catalog (
            grinder_code VARCHAR(50) PRIMARY KEY,
            brand_name VARCHAR(60) NOT NULL,
            model_name VARCHAR(80) NOT NULL,
            burr_type VARCHAR(40) NOT NULL DEFAULT 'Conical Steel',
            microns_per_click REAL NOT NULL,
            zero_burr_offset_microns REAL NOT NULL DEFAULT 0.0,
            min_clicks REAL NOT NULL DEFAULT 5.0,
            max_clicks REAL NOT NULL DEFAULT 60.0,
            click_step REAL NOT NULL DEFAULT 1.0,
            display_unit VARCHAR(20) NOT NULL DEFAULT 'Clicks',
            is_popular BOOLEAN NOT NULL DEFAULT TRUE
        )"#,
        r#"INSERT INTO grinder_calibration_catalog
            (grinder_code, brand_name, model_name, burr_type, microns_per_click, zero_burr_offset_microns, min_clicks, max_clicks, click_step, display_unit)
        VALUES
            ('COMANDANTE_C40_STD',     'Comandante', 'C40 MK4 (Standard)',   'Nitro Blade Conical', 30.0,   0.0,  8,  45, 1.0, 'Clicks'),
            ('COMANDANTE_C40_REDCLIX', 'Comandante', 'C40 MK4 (Red Clix)',   'Nitro Blade Conical', 15.0,   0.0, 16,  90, 1.0, 'Clicks'),
            ('TIMEMORE_C2_C3',         'Timemore',   'Chestnut C2 / C3',     'S2C 660 Conical',     42.0,  40.0,  8,  32, 1.0, 'Clicks'),
            ('TIMEMORE_SCULPTOR_078',  'Timemore',   'Sculptor 078',         '78mm Turbo Flat',     55.0,  90.0,  1,  16, 0.5, 'Dial'),
            ('1ZPRESSO_K_ULTRA',       '1Zpresso',   'K-Ultra / K-Max',      '48mm Heptagonal',     20.0,  30.0, 20,  95, 1.0, 'Clicks'),
            ('1ZPRESSO_ZP6_SPECIAL',   '1Zpresso',   'ZP6 Special',          '48mm Clarity Burr',   22.0,  60.0, 15,  70, 1.0, 'Clicks'),
            ('1ZPRESSO_JX_PRO',        '1Zpresso',   'JX-Pro / J-Ultra',     '48mm Conical',        12.5,  40.0, 20, 120, 1.0, 'Clicks'),
            ('KINGRINDER_K6',          'KINGrinder', 'K6 External',          '48mm Heptagonal',     16.0,  20.0, 25, 130, 1.0, 'Clicks'),
            ('FELLOW_ODE_GEN2',        'Fellow',     'Ode Brew Grinder G2',  '64mm SSP/Gen2 Flat',  60.0, 220.0,  1,  11, 0.3, 'Dial'),
            ('DF64_GEN2',              'Turin/DF',   'DF64 Gen 2',           '64mm Flat DLC',       14.0,  50.0, 10,  90, 1.0, 'Dial'),
            ('BARATZA_ENCORE',         'Baratza',    'Encore / ESP',         '40mm M2 Conical',     35.0, 150.0,  4,  40, 1.0, 'Setting'),
            ('LATINA_SUMBA_N600',      'Latina',     'N600 / Sumba Electric','60mm Flat Steel',     95.0, 120.0,  1,   8, 0.5, 'Dial')
        ON CONFLICT (grinder_code) DO NOTHING"#,
        r#"CREATE TABLE IF NOT EXISTS user_pro_barista_lab_settings (
            user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
            active_grinder_code VARCHAR(50) REFERENCES grinder_calibration_catalog(grinder_code) ON DELETE SET NULL,
            custom_grinder_name VARCHAR(80),
            custom_microns_per_click REAL,
            user_zero_click_offset REAL NOT NULL DEFAULT 0.0,
            owned_gear_vault_json JSONB NOT NULL DEFAULT '[]'::jsonb,
            auto_scale_world_recipes BOOLEAN NOT NULL DEFAULT TRUE,
            preferred_coffee_dose_g REAL NOT NULL DEFAULT 15.0 CHECK (preferred_coffee_dose_g BETWEEN 8.0 AND 60.0),
            preferred_brew_ratio REAL NOT NULL DEFAULT 15.0 CHECK (preferred_brew_ratio BETWEEN 10.0 AND 20.0),
            flavor_bias_mode VARCHAR(24) NOT NULL DEFAULT 'BALANCED',
            water_profile_preset VARCHAR(30) NOT NULL DEFAULT 'SCA_BALANCED',
            custom_water_gh_ppm SMALLINT DEFAULT 70,
            custom_water_kh_ppm SMALLINT DEFAULT 35,
            tts_voice_enabled BOOLEAN NOT NULL DEFAULT TRUE,
            tts_language_mode VARCHAR(16) NOT NULL DEFAULT 'id-ID',
            tts_pre_alert_lead_sec SMALLINT NOT NULL DEFAULT 5 CHECK (tts_pre_alert_lead_sec BETWEEN 2 AND 10),
            tts_speech_rate REAL NOT NULL DEFAULT 1.0 CHECK (tts_speech_rate BETWEEN 0.75 AND 1.35),
            tts_voice_pitch REAL NOT NULL DEFAULT 1.0 CHECK (tts_voice_pitch BETWEEN 0.8 AND 1.25),
            ambient_brew_soundscape VARCHAR(30) NOT NULL DEFAULT 'NONE',
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )"#,
    ]
}
