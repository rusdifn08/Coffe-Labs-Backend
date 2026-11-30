use axum::{
    routing::{delete, get, patch, post, put},
    Router,
};

use crate::{
    core::AppState,
    modules::seller_store::handlers::{
        media_upload_handler, order_fulfillment_handler, product_manager_handler,
        store_profile_handler, voucher_showcase_handler,
    },
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/seller-store/dashboard", get(store_profile_handler::get_dashboard))
        .route("/api/v1/seller-store/create", post(store_profile_handler::create_store))
        .route("/api/v1/seller-store/settings", put(store_profile_handler::update_settings))
        .route("/api/v1/seller-store/media/sign", post(media_upload_handler::sign_media_upload))
        .route(
            "/api/v1/seller-store/products",
            get(product_manager_handler::list_products)
                .post(product_manager_handler::create_product),
        )
        .route(
            "/api/v1/seller-store/products/{product_id}",
            put(product_manager_handler::update_product)
                .delete(product_manager_handler::delete_product),
        )
        .route(
            "/api/v1/seller-store/products/{product_id}/duplicate",
            post(product_manager_handler::duplicate_product),
        )
        .route(
            "/api/v1/seller-store/products/{product_id}/quick-stock-price",
            patch(product_manager_handler::quick_price_stock),
        )
        .route(
            "/api/v1/seller-store/products/{product_id}/status",
            patch(product_manager_handler::update_status),
        )
        .route(
            "/api/v1/seller-store/showcases",
            get(voucher_showcase_handler::list_showcases)
                .post(voucher_showcase_handler::create_showcase),
        )
        .route(
            "/api/v1/seller-store/showcases/{showcase_id}",
            delete(voucher_showcase_handler::delete_showcase),
        )
        .route(
            "/api/v1/seller-store/vouchers",
            get(voucher_showcase_handler::list_vouchers)
                .post(voucher_showcase_handler::create_voucher),
        )
        .route(
            "/api/v1/seller-store/vouchers/{voucher_id}/toggle",
            patch(voucher_showcase_handler::toggle_voucher),
        )
        .route(
            "/api/v1/seller-store/vouchers/{voucher_id}",
            delete(voucher_showcase_handler::delete_voucher),
        )
        .route("/api/v1/seller-store/orders", get(order_fulfillment_handler::list_orders))
        .route("/api/v1/seller-store/orders/{order_id}/ship", post(order_fulfillment_handler::ship_order))
        .route("/api/v1/seller-store/orders/{order_id}/cancel", post(order_fulfillment_handler::cancel_order))
        .route("/api/v1/marketplace/stores", get(order_fulfillment_handler::list_public_stores))
        .route(
            "/api/v1/marketplace/stores/{store_slug}",
            get(order_fulfillment_handler::get_public_storefront),
        )
}
