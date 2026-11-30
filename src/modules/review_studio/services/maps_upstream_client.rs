use reqwest::{redirect::Policy, Client};
use serde_json::{json, Value};
use std::time::Duration;

use crate::modules::review_studio::{
    error::ReviewStudioError,
    url_security::{extract_chij_from_html, validate_google_maps_url, ParsedMapsTokens},
};

pub fn build_safe_http_client() -> Result<Client, ReviewStudioError> {
    let policy = Policy::custom(|attempt| {
        if attempt.previous().len() >= 5 {
            return attempt.stop();
        }
        if validate_google_maps_url(attempt.url().as_str()).is_err() {
            return attempt.error("Blocked redirect host");
        }
        attempt.follow()
    });
    Client::builder()
        .timeout(Duration::from_secs(6))
        .redirect(policy)
        .user_agent("Mozilla/5.0 (compatible; CoffeeLabsBot/2.5)")
        .build()
        .map_err(|e| ReviewStudioError::UpstreamFetchFailed(e.to_string()))
}

pub fn merge_tokens(base: &mut ParsedMapsTokens, next: ParsedMapsTokens) {
    if base.direct_place_id.is_none() {
        base.direct_place_id = next.direct_place_id;
    }
    if base.direct_review_url_override.is_none() {
        base.direct_review_url_override = next.direct_review_url_override;
    }
    if base.place_name.is_none() {
        base.place_name = next.place_name;
    }
    if base.latitude.is_none() {
        base.latitude = next.latitude;
    }
    if base.longitude.is_none() {
        base.longitude = next.longitude;
    }
    if base.ftid_hex.is_none() {
        base.ftid_hex = next.ftid_hex;
    }
    if base.cid_dec.is_none() {
        base.cid_dec = next.cid_dec;
    }
}

pub async fn query_google_places(
    api_key: &str,
    query: &str,
    lat: Option<f64>,
    lng: Option<f64>,
) -> Option<(String, String, Option<f32>, Option<i32>)> {
    let client = Client::builder().timeout(Duration::from_secs(5)).build().ok()?;
    let mut body = json!({ "textQuery": query, "maxResultCount": 1 });
    if let (Some(la), Some(ln)) = (lat, lng) {
        body["locationBias"] = json!({
            "circle": {
                "center": { "latitude": la, "longitude": ln },
                "radius": 120.0
            }
        });
    }
    let resp = client
        .post("https://places.googleapis.com/v1/places:searchText")
        .header("X-Goog-Api-Key", api_key)
        .header(
            "X-Goog-FieldMask",
            "places.id,places.displayName,places.rating,places.userRatingCount",
        )
        .json(&body)
        .send()
        .await
        .ok()?;
    let json_val = resp.json::<Value>().await.ok()?;
    let first = json_val.get("places")?.as_array()?.first()?;
    let pid = first.get("id")?.as_str()?.to_string();
    let name = first
        .get("displayName")
        .and_then(|d| d.get("text"))
        .and_then(|t| t.as_str())
        .unwrap_or_default()
        .to_string();
    let rating = first.get("rating").and_then(|r| r.as_f64()).map(|r| r as f32);
    let cnt = first
        .get("userRatingCount")
        .and_then(|c| c.as_i64())
        .map(|c| c as i32);
    Some((pid, name, rating, cnt))
}

pub async fn fetch_chij_by_cid(cid: &str, ftid: Option<&str>) -> Option<String> {
    let client = build_safe_http_client().ok()?;
    let url = format!("https://maps.google.com/?cid={cid}");
    let body = client.get(&url).send().await.ok()?.text().await.ok()?;
    extract_chij_from_html(&body, ftid)
}
