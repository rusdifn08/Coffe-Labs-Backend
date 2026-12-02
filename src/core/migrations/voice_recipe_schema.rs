pub fn statements() -> &'static [&'static str] {
    &[
        r#"DO $$
        BEGIN
            IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'voice_stt_provider_kind') THEN
                CREATE TYPE voice_stt_provider_kind AS ENUM ('GROQ_WHISPER_TURBO', 'CLOUDFLARE_WHISPER_TURBO', 'TEXT_BYPASS');
            END IF;
            IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'voice_llm_provider_kind') THEN
                CREATE TYPE voice_llm_provider_kind AS ENUM ('GEMINI_FLASH_LITE', 'GROQ_OSS_QWEN', 'CLOUDFLARE_LLAMA_FP8', 'LOCAL_DETERMINISTIC');
            END IF;
            IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'voice_parse_status_kind') THEN
                CREATE TYPE voice_parse_status_kind AS ENUM ('SUCCESS', 'STT_FAILED', 'LLM_FAILED', 'VALIDATION_FAILED', 'QUOTA_EXCEEDED');
            END IF;
        END
        $$"#,
        r#"CREATE TABLE IF NOT EXISTS voice_recipe_parse_logs (
            id UUID PRIMARY KEY,
            user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            account_tier_snapshot VARCHAR(20) NOT NULL DEFAULT 'Trial',
            command_mode VARCHAR(24) NOT NULL DEFAULT 'CREATE_RECIPE',
            audio_mime_type VARCHAR(40) NOT NULL DEFAULT 'audio/mp4',
            audio_size_bytes INT NOT NULL CHECK (audio_size_bytes >= 0 AND audio_size_bytes <= 1048576),
            audio_duration_sec REAL NOT NULL CHECK (audio_duration_sec >= 0.0 AND audio_duration_sec <= 65.0),
            stt_provider_used voice_stt_provider_kind,
            stt_fallback_triggered BOOLEAN NOT NULL DEFAULT FALSE,
            stt_latency_ms INT NOT NULL DEFAULT 0,
            llm_provider_used voice_llm_provider_kind,
            llm_fallback_triggered BOOLEAN NOT NULL DEFAULT FALSE,
            llm_prompt_tokens INT NOT NULL DEFAULT 0,
            llm_completion_tokens INT NOT NULL DEFAULT 0,
            llm_latency_ms INT NOT NULL DEFAULT 0,
            total_pipeline_latency_ms INT NOT NULL DEFAULT 0,
            status voice_parse_status_kind NOT NULL DEFAULT 'SUCCESS',
            cleaned_transcript TEXT,
            normalized_recipe_json JSONB,
            assumed_fields_json JSONB NOT NULL DEFAULT '[]'::jsonb,
            math_corrections_applied_json JSONB NOT NULL DEFAULT '[]'::jsonb,
            error_code VARCHAR(60),
            saved_to_recipe_id UUID,
            was_edited_by_user BOOLEAN NOT NULL DEFAULT FALSE,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )"#,
        "CREATE INDEX IF NOT EXISTS idx_voice_parse_logs_user_daily ON voice_recipe_parse_logs (user_id, created_at DESC)",
        "CREATE INDEX IF NOT EXISTS idx_voice_parse_logs_provider_health ON voice_recipe_parse_logs (created_at DESC, stt_provider_used, llm_provider_used)",
        r#"CREATE TABLE IF NOT EXISTS user_personal_recipes (
            id UUID PRIMARY KEY,
            user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            source_voice_log_id UUID REFERENCES voice_recipe_parse_logs(id) ON DELETE SET NULL,
            created_via VARCHAR(24) NOT NULL DEFAULT 'VOICE_AI',
            title VARCHAR(140) NOT NULL,
            method_id VARCHAR(50) NOT NULL,
            method_display_name VARCHAR(80) NOT NULL,
            archetype VARCHAR(30) NOT NULL DEFAULT 'POUR_OVER',
            bean_name VARCHAR(140),
            bean_origin VARCHAR(120),
            bean_process VARCHAR(60),
            coffee_dose_g REAL NOT NULL CHECK (coffee_dose_g BETWEEN 5.0 AND 250.0),
            water_total_ml REAL NOT NULL CHECK (water_total_ml BETWEEN 15.0 AND 3000.0),
            ice_grams REAL NOT NULL DEFAULT 0.0,
            brew_ratio REAL NOT NULL,
            primary_temp_c SMALLINT NOT NULL CHECK (primary_temp_c BETWEEN 4 AND 100),
            secondary_temp_c SMALLINT,
            target_grind_microns INT NOT NULL DEFAULT 650,
            grind_label VARCHAR(40) NOT NULL DEFAULT 'Medium-Fine',
            target_duration_sec INT NOT NULL CHECK (target_duration_sec BETWEEN 15 AND 86400),
            pour_steps_json JSONB NOT NULL DEFAULT '[]'::jsonb,
            notes TEXT NOT NULL DEFAULT '',
            linked_world_recipe_id UUID REFERENCES creator_world_recipes(id) ON DELETE SET NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )"#,
        "CREATE INDEX IF NOT EXISTS idx_user_personal_recipes_owner ON user_personal_recipes (user_id, updated_at DESC)",
        r#"INSERT INTO toolkit_feature_controls
            (feature_key, display_name, group_section, route_prefix, api_path_prefixes, display_order)
        VALUES
            ('VOICE_TO_RECIPE_AI', 'Buat Resep via Suara AI', 'SMART_TOOLS', '/recipes/voice-creator', '["/api/v1/recipes/voice-parse"]'::jsonb, 18)
        ON CONFLICT (feature_key) DO NOTHING"#,
    ]
}
