use super::url_security::{
    build_direct_review_url, extract_chij_from_html, extract_tokens, validate_google_maps_url,
};

#[test]
fn ssrf_guard_blocks_private_and_non_google_hosts() {
    assert!(validate_google_maps_url("http://127.0.0.1/admin").is_err());
    assert!(validate_google_maps_url("https://127.0.0.1/admin").is_err());
    assert!(validate_google_maps_url("http://169.254.169.254/latest/meta-data").is_err());
    assert!(validate_google_maps_url("https://169.254.169.254/latest/meta-data").is_err());
    assert!(validate_google_maps_url("https://localhost:8080/maps").is_err());
    assert!(validate_google_maps_url("https://evil.com/maps/place/Cafe").is_err());
    assert!(validate_google_maps_url("http://maps.google.com/?cid=123").is_err());

    assert!(validate_google_maps_url("https://maps.app.goo.gl/8xK9m2AbCd").is_ok());
    assert!(validate_google_maps_url("https://www.google.com/maps/place/Prime+Cafe").is_ok());
    assert!(validate_google_maps_url("https://g.page/r/CYz9xAbCdEf/review").is_ok());
}

#[test]
fn parser_extracts_place_name_coords_ftid_cid_and_direct_url() {
    let raw = "https://www.google.com/maps/place/Prime+Cafe+Sumedang/@-6.8581,107.9214,17z/data=!4m6!3m5!1s0x2e68d1a2c3d4e5f1:0x4f9a82b1c2d3e4f5!8m2!3d-6.8581!4d107.9214";
    let url = validate_google_maps_url(raw).expect("valid Google Maps URL");
    let tokens = extract_tokens(&url);

    assert_eq!(tokens.place_name.as_deref(), Some("Prime Cafe Sumedang"));
    assert_eq!(tokens.latitude, Some(-6.8581));
    assert_eq!(tokens.longitude, Some(107.9214));
    assert_eq!(
        tokens.ftid_hex.as_deref(),
        Some("0x2e68d1a2c3d4e5f1:0x4f9a82b1c2d3e4f5")
    );
    assert!(tokens.cid_dec.is_some());

    let direct = build_direct_review_url("ChIJN1t_tDeuEmsRUsoyG83frY4");
    assert_eq!(
        direct,
        "https://search.google.com/local/writereview?placeid=ChIJN1t_tDeuEmsRUsoyG83frY4"
    );

    let html_sample = r#"window.APP_INIT=[[null,"0x2e68d1a2c3d4e5f1:0x4f9a82b1c2d3e4f5",null,"ChIJ1234567890abcdef_GHIJK"]];"#;
    assert_eq!(
        extract_chij_from_html(html_sample, tokens.ftid_hex.as_deref()).as_deref(),
        Some("ChIJ1234567890abcdef_GHIJK")
    );
}
