pub fn statements() -> &'static [&'static str] {
    &[
        r#"DO $$
        BEGIN
            CREATE TYPE review_card_template_kind AS ENUM (
                'GOOGLE_QUAD_FRAME',
                'MINIMALIST_NFC_CARD',
                'ESPRESSO_LUXURY_DARK',
                'CAFE_TABLE_COMBO'
            );
        EXCEPTION
            WHEN duplicate_object THEN NULL;
        END $$"#,
        r#"DO $$
        BEGIN
            CREATE TYPE review_qr_routing_mode AS ENUM (
                'DIRECT_GOOGLE_REVIEW',
                'TRACKED_SHORT_REDIRECT'
            );
        EXCEPTION
            WHEN duplicate_object THEN NULL;
        END $$"#,
        r#"CREATE TABLE IF NOT EXISTS google_review_qr_cards (
            id UUID PRIMARY KEY,
            owner_user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            store_id UUID REFERENCES business_store_configs(id) ON DELETE SET NULL,
            cafe_display_name VARCHAR(120) NOT NULL,
            original_maps_url TEXT NOT NULL,
            resolved_place_id VARCHAR(120) NOT NULL,
            resolved_cid VARCHAR(40),
            direct_review_url TEXT NOT NULL,
            short_code VARCHAR(16) NOT NULL UNIQUE,
            serial_number VARCHAR(32) NOT NULL UNIQUE,
            routing_mode review_qr_routing_mode NOT NULL DEFAULT 'DIRECT_GOOGLE_REVIEW',
            template_kind review_card_template_kind NOT NULL DEFAULT 'GOOGLE_QUAD_FRAME',
            size_preset_code VARCHAR(32) NOT NULL DEFAULT 'STANDEE_A6',
            width_mm REAL NOT NULL DEFAULT 105.0 CHECK (width_mm BETWEEN 35.0 AND 420.0),
            height_mm REAL NOT NULL DEFAULT 148.0 CHECK (height_mm BETWEEN 35.0 AND 594.0),
            include_bleed_crop_marks BOOLEAN NOT NULL DEFAULT TRUE,
            design_config_json JSONB NOT NULL DEFAULT '{}'::jsonb,
            initial_google_rating REAL,
            initial_reviews_count INT,
            total_scans_count BIGINT NOT NULL DEFAULT 0,
            last_scanned_at TIMESTAMPTZ,
            preview_cloudinary_url TEXT,
            is_active BOOLEAN NOT NULL DEFAULT TRUE,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )"#,
        r#"CREATE INDEX IF NOT EXISTS idx_review_qr_cards_owner
            ON google_review_qr_cards (owner_user_id, updated_at DESC)
            WHERE is_active = TRUE"#,
        r#"CREATE INDEX IF NOT EXISTS idx_review_qr_cards_short_code
            ON google_review_qr_cards (short_code)
            WHERE is_active = TRUE"#,
        r#"CREATE TABLE IF NOT EXISTS google_review_scan_daily_stats (
            card_id UUID NOT NULL REFERENCES google_review_qr_cards(id) ON DELETE CASCADE,
            scan_date DATE NOT NULL,
            scans_count INT NOT NULL DEFAULT 1,
            PRIMARY KEY (card_id, scan_date)
        )"#,
        r#"INSERT INTO toolkit_feature_controls
            (feature_key, display_name, group_section, route_prefix, api_path_prefixes, display_order)
        VALUES
            ('GOOGLE_REVIEW_STUDIO', 'Stiker QR Google Review', 'BISNIS_KAFE', '/toolkit/google-review-studio', '["/api/v1/review-studio"]'::jsonb, 14)
        ON CONFLICT (feature_key) DO NOTHING"#,
    ]
}
