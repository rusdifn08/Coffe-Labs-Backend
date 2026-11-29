pub fn statements() -> &'static [&'static str] {
    &[
        r#"DO $$ BEGIN
            CREATE TYPE order_item_station_kind AS ENUM (
                'KITCHEN_FOOD', 'PASTRY_BAKERY', 'BAR_DRINK', 'MANUAL_BREW_LIVE'
            );
        EXCEPTION WHEN duplicate_object THEN NULL;
        END $$;"#,
        r#"DO $$ BEGIN
            CREATE TYPE table_order_item_status AS ENUM (
                'QUEUED', 'COOKING', 'PREPARING', 'BREWING_LIVE',
                'PLATING', 'READY_TO_SERVE', 'SERVED', 'CANCELLED'
            );
        EXCEPTION WHEN duplicate_object THEN NULL;
        END $$;"#,
        r#"DO $$ BEGIN
            CREATE TYPE table_order_overall_status AS ENUM (
                'ACTIVE', 'ALL_SERVED', 'CLOSED_CLEARED'
            );
        EXCEPTION WHEN duplicate_object THEN NULL;
        END $$;"#,
        r#"CREATE TABLE IF NOT EXISTS table_live_orders (
            id UUID PRIMARY KEY,
            store_id UUID NOT NULL REFERENCES business_livebrew_branding(store_id) ON DELETE CASCADE,
            seat_id UUID NOT NULL REFERENCES business_cafe_seats(id) ON DELETE CASCADE,
            order_number VARCHAR(32) NOT NULL,
            customer_name VARCHAR(80) NOT NULL DEFAULT 'Tamu',
            customer_notes VARCHAR(240),
            overall_status table_order_overall_status NOT NULL DEFAULT 'ACTIVE',
            aggregate_version BIGINT NOT NULL DEFAULT 1,
            created_by_user_id UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            closed_at TIMESTAMPTZ,
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        );"#,
        r#"CREATE INDEX IF NOT EXISTS idx_table_live_orders_seat_active
            ON table_live_orders (seat_id, created_at DESC)
            WHERE overall_status <> 'CLOSED_CLEARED';"#,
        r#"CREATE INDEX IF NOT EXISTS idx_table_live_orders_store_active
            ON table_live_orders (store_id, overall_status, created_at DESC);"#,
        r#"CREATE TABLE IF NOT EXISTS table_order_items (
            id UUID PRIMARY KEY,
            order_id UUID NOT NULL REFERENCES table_live_orders(id) ON DELETE CASCADE,
            seat_id UUID NOT NULL REFERENCES business_cafe_seats(id) ON DELETE CASCADE,
            station_kind order_item_station_kind NOT NULL DEFAULT 'BAR_DRINK',
            item_name VARCHAR(140) NOT NULL,
            quantity SMALLINT NOT NULL DEFAULT 1 CHECK (quantity > 0),
            variant_notes VARCHAR(160),
            status table_order_item_status NOT NULL DEFAULT 'QUEUED',
            estimated_minutes SMALLINT NOT NULL DEFAULT 5 CHECK (estimated_minutes BETWEEN 0 AND 180),
            status_started_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            eta_target_at TIMESTAMPTZ,
            ready_at TIMESTAMPTZ,
            served_at TIMESTAMPTZ,
            linked_live_brew_session_id UUID REFERENCES live_brew_real_sessions(id) ON DELETE SET NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        );"#,
        r#"CREATE INDEX IF NOT EXISTS idx_table_order_items_order
            ON table_order_items (order_id, created_at ASC);"#,
        r#"CREATE INDEX IF NOT EXISTS idx_table_order_items_seat_active
            ON table_order_items (seat_id, status)
            WHERE status NOT IN ('SERVED', 'CANCELLED');"#,
    ]
}
