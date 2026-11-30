pub fn statements() -> &'static [&'static str] {
    &[
        r#"DO $$
        BEGIN
            IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'waiter_call_reason_kind') THEN
                CREATE TYPE waiter_call_reason_kind AS ENUM (
                    'GENERAL_ASSISTANCE',
                    'EXTRA_ORDER',
                    'REQUEST_BILL',
                    'WATER_OR_TISSUE',
                    'CLEAN_TABLE'
                );
            END IF;
        END
        $$"#,
        r#"DO $$
        BEGIN
            IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'waiter_call_status') THEN
                CREATE TYPE waiter_call_status AS ENUM (
                    'RINGING',
                    'ESCALATED_URGENT',
                    'ACKNOWLEDGED',
                    'RESOLVED',
                    'CANCELLED_BY_GUEST',
                    'EXPIRED'
                );
            END IF;
        END
        $$"#,
        r#"CREATE TABLE IF NOT EXISTS business_waiter_call_settings (
            store_id UUID PRIMARY KEY REFERENCES business_livebrew_branding(store_id) ON DELETE CASCADE,
            is_enabled BOOLEAN NOT NULL DEFAULT TRUE,
            default_quick_reply_message VARCHAR(120) NOT NULL DEFAULT 'Baik, Ditunggu!',
            secondary_quick_reply_message VARCHAR(120) NOT NULL DEFAULT 'Mohon tunggu 2 menit, kami segera datang!',
            escalation_timeout_sec INT NOT NULL DEFAULT 45 CHECK (escalation_timeout_sec BETWEEN 15 AND 180),
            cooldown_after_resolve_sec INT NOT NULL DEFAULT 90 CHECK (cooldown_after_resolve_sec BETWEEN 15 AND 600),
            enforce_operating_hours BOOLEAN NOT NULL DEFAULT FALSE,
            open_time_local VARCHAR(5) NOT NULL DEFAULT '08:00',
            close_time_local VARCHAR(5) NOT NULL DEFAULT '23:00',
            timezone_iana VARCHAR(64) NOT NULL DEFAULT 'Asia/Jakarta',
            require_geofence_check BOOLEAN NOT NULL DEFAULT FALSE,
            store_lat DOUBLE PRECISION NULL,
            store_lng DOUBLE PRECISION NULL,
            max_geofence_meters INT NOT NULL DEFAULT 150 CHECK (max_geofence_meters BETWEEN 30 AND 1000),
            ringtone_profile VARCHAR(32) NOT NULL DEFAULT 'CAFE_BELL_CHIME',
            mute_when_aod_kiosk_active BOOLEAN NOT NULL DEFAULT FALSE,
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )"#,
        r#"CREATE TABLE IF NOT EXISTS table_waiter_calls (
            id UUID PRIMARY KEY,
            store_id UUID NOT NULL REFERENCES business_livebrew_branding(store_id) ON DELETE CASCADE,
            seat_id UUID NOT NULL REFERENCES business_cafe_seats(id) ON DELETE CASCADE,
            seat_label_snapshot VARCHAR(64) NOT NULL,
            zone_area_snapshot VARCHAR(64) NOT NULL DEFAULT 'Indoor',
            reason_kind waiter_call_reason_kind NOT NULL DEFAULT 'GENERAL_ASSISTANCE',
            guest_note VARCHAR(160) NULL,
            guest_session_token VARCHAR(64) NOT NULL,
            guest_ip_hash VARCHAR(64) NOT NULL,
            status waiter_call_status NOT NULL DEFAULT 'RINGING',
            ring_count SMALLINT NOT NULL DEFAULT 1,
            quick_reply_message VARCHAR(160) NULL,
            claimed_by_user_id UUID NULL REFERENCES users(id) ON DELETE SET NULL,
            claimed_by_name VARCHAR(120) NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            escalated_at TIMESTAMPTZ NULL,
            acknowledged_at TIMESTAMPTZ NULL,
            resolved_at TIMESTAMPTZ NULL,
            ack_latency_ms INT NULL,
            total_resolution_ms INT NULL,
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )"#,
        r#"CREATE INDEX IF NOT EXISTS idx_waiter_calls_store_active
            ON table_waiter_calls (store_id, status, created_at DESC)
            WHERE status IN ('RINGING', 'ESCALATED_URGENT', 'ACKNOWLEDGED')"#,
        "CREATE INDEX IF NOT EXISTS idx_waiter_calls_seat_recent ON table_waiter_calls (seat_id, resolved_at DESC)",
        "CREATE INDEX IF NOT EXISTS idx_waiter_calls_store_analytics ON table_waiter_calls (store_id, created_at DESC)",
        r#"INSERT INTO toolkit_feature_controls
            (feature_key, display_name, group_section, route_prefix, api_path_prefixes, display_order)
        VALUES
            ('QR_WAITER_CALL', 'QR Panggil Waiters', 'MONETISASI_BISNIS', '/waiter-call', '["/api/v1/waiter-call"]'::jsonb, 26)
        ON CONFLICT (feature_key) DO NOTHING"#,
    ]
}
