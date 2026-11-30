pub fn statements() -> &'static [&'static str] {
    &[
        r#"DO $$ BEGIN
            IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'seller_product_lifecycle_status') THEN
                CREATE TYPE seller_product_lifecycle_status AS ENUM ('ACTIVE', 'OUT_OF_STOCK', 'ARCHIVED', 'DRAFT');
            END IF;
        END $$"#,
        r#"DO $$ BEGIN
            IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'seller_order_fulfillment_status') THEN
                CREATE TYPE seller_order_fulfillment_status AS ENUM ('PENDING_PAYMENT', 'TO_SHIP', 'SHIPPING', 'COMPLETED', 'CANCELLED');
            END IF;
        END $$"#,
        r#"DO $$ BEGIN
            IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'store_voucher_discount_kind') THEN
                CREATE TYPE store_voucher_discount_kind AS ENUM ('FIXED_IDR', 'PERCENTAGE_BPS');
            END IF;
        END $$"#,
        r#"CREATE TABLE IF NOT EXISTS marketplace_seller_stores (
            id UUID PRIMARY KEY,
            owner_user_id UUID NOT NULL UNIQUE REFERENCES users(id) ON DELETE CASCADE,
            linked_roastery_id UUID REFERENCES coffee_roasteries(id) ON DELETE SET NULL,
            store_slug VARCHAR(90) NOT NULL UNIQUE,
            store_name VARCHAR(120) NOT NULL,
            store_description TEXT NOT NULL DEFAULT '',
            logo_url TEXT NOT NULL,
            logo_cloudinary_public_id TEXT,
            logo_blurhash VARCHAR(40),
            logo_size_bytes INT NOT NULL DEFAULT 0,
            banner_url TEXT,
            banner_cloudinary_public_id TEXT,
            banner_blurhash VARCHAR(40),
            banner_size_bytes INT NOT NULL DEFAULT 0,
            city_origin VARCHAR(100) NOT NULL,
            province VARCHAR(80) NOT NULL DEFAULT '',
            pickup_address TEXT NOT NULL DEFAULT '',
            postal_code VARCHAR(12),
            pickup_latitude DOUBLE PRECISION,
            pickup_longitude DOUBLE PRECISION,
            whatsapp_cs VARCHAR(32),
            is_vacation_mode BOOLEAN NOT NULL DEFAULT FALSE,
            vacation_notice_text VARCHAR(200) NOT NULL DEFAULT 'Toko sedang libur sementara. Pesanan akan dibuka kembali segera!',
            operating_hours_summary VARCHAR(100) NOT NULL DEFAULT 'Senin - Sabtu, 09:00 - 18:00 WIB',
            enabled_couriers_json JSONB NOT NULL DEFAULT '["JNE","JNT","SICEPAT","ANTERAJA","GOSEND_INSTANT","SELF_PICKUP"]'::jsonb,
            allow_self_pickup BOOLEAN NOT NULL DEFAULT TRUE,
            default_preorder_days SMALLINT NOT NULL DEFAULT 0 CHECK (default_preorder_days BETWEEN 0 AND 14),
            chat_auto_reply_enabled BOOLEAN NOT NULL DEFAULT TRUE,
            chat_auto_reply_message VARCHAR(400) NOT NULL DEFAULT 'Halo! Terima kasih sudah menghubungi toko kami di Coffee Labs. Ada biji kopi atau alat seduh yang bisa kami bantu?',
            chat_quick_replies_json JSONB NOT NULL DEFAULT '["Halo kak, stok ready dan fresh roast ya!","Pengiriman dilakukan maksimal H+1 setelah order masuk."]'::jsonb,
            payout_bank_name VARCHAR(60),
            payout_account_number VARCHAR(64),
            payout_account_holder VARCHAR(120),
            is_official_business_mall BOOLEAN NOT NULL DEFAULT TRUE,
            active_products_count INT NOT NULL DEFAULT 0,
            total_orders_completed INT NOT NULL DEFAULT 0,
            followers_count INT NOT NULL DEFAULT 0,
            avg_rating REAL NOT NULL DEFAULT 5.0,
            chat_response_rate_pct SMALLINT NOT NULL DEFAULT 100,
            is_active BOOLEAN NOT NULL DEFAULT TRUE,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )"#,
        "CREATE INDEX IF NOT EXISTS idx_seller_stores_slug ON marketplace_seller_stores (store_slug) WHERE is_active = TRUE",
        r#"CREATE TABLE IF NOT EXISTS seller_store_showcases (
            id UUID PRIMARY KEY,
            store_id UUID NOT NULL REFERENCES marketplace_seller_stores(id) ON DELETE CASCADE,
            name VARCHAR(80) NOT NULL,
            display_order SMALLINT NOT NULL DEFAULT 0,
            products_count INT NOT NULL DEFAULT 0,
            is_active BOOLEAN NOT NULL DEFAULT TRUE,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            CONSTRAINT uq_store_showcase_name UNIQUE (store_id, name)
        )"#,
        r#"ALTER TABLE marketplace_products
            ADD COLUMN IF NOT EXISTS seller_store_id UUID REFERENCES marketplace_seller_stores(id) ON DELETE CASCADE,
            ADD COLUMN IF NOT EXISTS showcase_id UUID REFERENCES seller_store_showcases(id) ON DELETE SET NULL,
            ADD COLUMN IF NOT EXISTS lifecycle_status seller_product_lifecycle_status NOT NULL DEFAULT 'ACTIVE',
            ADD COLUMN IF NOT EXISTS primary_image_blurhash VARCHAR(40),
            ADD COLUMN IF NOT EXISTS primary_image_size_bytes INT NOT NULL DEFAULT 0,
            ADD COLUMN IF NOT EXISTS gallery_assets_json JSONB NOT NULL DEFAULT '[]'::jsonb,
            ADD COLUMN IF NOT EXISTS has_variants BOOLEAN NOT NULL DEFAULT FALSE,
            ADD COLUMN IF NOT EXISTS variant_axes_json JSONB NOT NULL DEFAULT '[]'::jsonb,
            ADD COLUMN IF NOT EXISTS min_price_idr BIGINT,
            ADD COLUMN IF NOT EXISTS max_price_idr BIGINT,
            ADD COLUMN IF NOT EXISTS shipping_weight_grams INT NOT NULL DEFAULT 250,
            ADD COLUMN IF NOT EXISTS is_preorder_fresh_roast BOOLEAN NOT NULL DEFAULT FALSE,
            ADD COLUMN IF NOT EXISTS preorder_days SMALLINT NOT NULL DEFAULT 0,
            ADD COLUMN IF NOT EXISTS seller_sku_code VARCHAR(64)"#,
        "CREATE INDEX IF NOT EXISTS idx_mkt_products_seller_status ON marketplace_products (seller_store_id, lifecycle_status, updated_at DESC) WHERE seller_store_id IS NOT NULL",
        r#"ALTER TABLE marketplace_product_variants
            ADD COLUMN IF NOT EXISTS variant_label VARCHAR(120) NOT NULL DEFAULT 'Standar',
            ADD COLUMN IF NOT EXISTS sku_code VARCHAR(64),
            ADD COLUMN IF NOT EXISTS original_price_idr BIGINT,
            ADD COLUMN IF NOT EXISTS shipping_weight_grams INT NOT NULL DEFAULT 250,
            ADD COLUMN IF NOT EXISTS variant_image_url TEXT,
            ADD COLUMN IF NOT EXISTS is_active BOOLEAN NOT NULL DEFAULT TRUE"#,
        r#"CREATE TABLE IF NOT EXISTS seller_store_vouchers (
            id UUID PRIMARY KEY,
            store_id UUID NOT NULL REFERENCES marketplace_seller_stores(id) ON DELETE CASCADE,
            voucher_code VARCHAR(24) NOT NULL,
            title VARCHAR(100) NOT NULL,
            discount_kind store_voucher_discount_kind NOT NULL DEFAULT 'FIXED_IDR',
            discount_value BIGINT NOT NULL CHECK (discount_value > 0),
            max_discount_cap_idr BIGINT,
            min_spend_idr BIGINT NOT NULL DEFAULT 0,
            usage_quota INT NOT NULL DEFAULT 50 CHECK (usage_quota > 0),
            used_count INT NOT NULL DEFAULT 0,
            starts_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            expires_at TIMESTAMPTZ NOT NULL,
            is_active BOOLEAN NOT NULL DEFAULT TRUE,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            CONSTRAINT uq_store_voucher_code UNIQUE (store_id, voucher_code)
        )"#,
        r#"CREATE TABLE IF NOT EXISTS seller_marketplace_orders (
            id UUID PRIMARY KEY,
            order_number VARCHAR(36) NOT NULL UNIQUE,
            store_id UUID NOT NULL REFERENCES marketplace_seller_stores(id) ON DELETE RESTRICT,
            buyer_user_id UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
            buyer_name VARCHAR(100) NOT NULL,
            shipping_address_text TEXT NOT NULL,
            courier_code VARCHAR(40) NOT NULL,
            tracking_resi_number VARCHAR(80),
            items_snapshot_json JSONB NOT NULL DEFAULT '[]'::jsonb,
            subtotal_idr BIGINT NOT NULL,
            voucher_discount_idr BIGINT NOT NULL DEFAULT 0,
            shipping_fee_idr BIGINT NOT NULL DEFAULT 0,
            grand_total_idr BIGINT NOT NULL,
            fulfillment_status seller_order_fulfillment_status NOT NULL DEFAULT 'TO_SHIP',
            seller_notes VARCHAR(200),
            shipped_at TIMESTAMPTZ,
            completed_at TIMESTAMPTZ,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )"#,
        "CREATE INDEX IF NOT EXISTS idx_seller_orders_store_status ON seller_marketplace_orders (store_id, fulfillment_status, created_at DESC)",
        "DELETE FROM marketplace_products WHERE seller_store_id IS NULL",
        r#"INSERT INTO toolkit_feature_controls
            (feature_key, display_name, group_section, route_prefix, api_path_prefixes, display_order)
        VALUES
            ('BUSINESS_SELLER_STORE', 'Toko Marketplace Saya', 'MONETISASI_BISNIS', '/toolkit/seller-store', '["/api/v1/seller-store"]'::jsonb, 27)
        ON CONFLICT (feature_key) DO NOTHING"#,
    ]
}
