use crate::modules::seller_store::{
    error::SellerStoreError,
    handlers::voucher_showcase_handler::compute_voucher_discount_idr,
    product_dto::SellerVariantInput,
    services::{
        cloudinary_gc_service::{validate_image_size_budget, MAX_SELLER_IMAGE_BYTES},
        seller_product_service::compute_pricing_and_lifecycle,
        seller_store_service::normalize_store_slug,
    },
};

#[test]
fn server_enforces_strict_160kb_image_size_budget() {
    assert!(validate_image_size_budget(0).is_ok());
    assert!(validate_image_size_budget(84_500).is_ok());
    assert!(validate_image_size_budget(MAX_SELLER_IMAGE_BYTES).is_ok());

    let rejected = validate_image_size_budget(MAX_SELLER_IMAGE_BYTES + 1);
    assert!(matches!(
        rejected,
        Err(SellerStoreError::ImageExceedsSizeBudget {
            size_bytes: 160_001,
            max_bytes: 160_000
        })
    ));

    let raw_5mb = validate_image_size_budget(5_200_000);
    assert!(matches!(raw_5mb, Err(SellerStoreError::ImageExceedsSizeBudget { .. })));
}

#[test]
fn product_pricing_and_out_of_stock_lifecycle_computed_atomically() {
    let variants = vec![
        SellerVariantInput {
            weight_grams: 100,
            grind_option: "Biji Utuh".to_string(),
            variant_label: "100g • Biji Utuh".to_string(),
            sku_code: None,
            price_idr: 75_000,
            original_price_idr: Some(90_000),
            stock_qty: 5,
            shipping_weight_grams: 120,
            variant_image_url: None,
        },
        SellerVariantInput {
            weight_grams: 250,
            grind_option: "V60".to_string(),
            variant_label: "250g • V60".to_string(),
            sku_code: None,
            price_idr: 165_000,
            original_price_idr: None,
            stock_qty: 10,
            shipping_weight_grams: 280,
            variant_image_url: None,
        },
    ];

    let (eff, min_p, max_p, stock, status, disc) = compute_pricing_and_lifecycle(
        true,
        100_000,
        0,
        Some(100_000),
        &variants,
        true,
    );
    assert_eq!(eff, 75_000);
    assert_eq!(min_p, 75_000);
    assert_eq!(max_p, 165_000);
    assert_eq!(stock, 15);
    assert_eq!(status, "ACTIVE");
    assert_eq!(disc, 25);

    let zero_variants = vec![SellerVariantInput {
        stock_qty: 0,
        ..variants[0].clone()
    }];
    let (_, _, _, z_stock, z_status, _) =
        compute_pricing_and_lifecycle(true, 75_000, 0, None, &zero_variants, true);
    assert_eq!(z_stock, 0);
    assert_eq!(z_status, "OUT_OF_STOCK");

    let (_, _, _, _, draft_status, _) =
        compute_pricing_and_lifecycle(false, 75_000, 0, None, &[], false);
    assert_eq!(draft_status, "DRAFT");
}

#[test]
fn normalize_store_slug_produces_clean_url_segments() {
    let slug = normalize_store_slug("  Fugol Coffee & Roastery! ");
    assert!(slug.starts_with("fugol-coffee-roastery-"));
    assert!(slug.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'));
}

#[test]
fn seller_voucher_discount_handles_fixed_and_percentage_bps_with_cap() {
    assert_eq!(compute_voucher_discount_idr("FIXED_IDR", 15_000, None, 100_000, 90_000), 0);
    assert_eq!(compute_voucher_discount_idr("FIXED_IDR", 15_000, None, 100_000, 120_000), 15_000);
    assert_eq!(
        compute_voucher_discount_idr("PERCENTAGE_BPS", 1000, Some(20_000), 50_000, 300_000),
        20_000
    );
    assert_eq!(
        compute_voucher_discount_idr("PERCENTAGE_BPS", 1000, Some(20_000), 50_000, 100_000),
        10_000
    );
}
