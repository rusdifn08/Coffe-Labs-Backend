use sha2::{Digest, Sha256};

use crate::core::{
    redis::{redis_get_bounded, redis_set_ex_bounded},
    AppState,
};
use crate::modules::review_studio::{
    dto::ResolvedGooglePlaceDto,
    error::ReviewStudioError,
    repositories::review_scan_repo,
    services::maps_upstream_client::{
        build_safe_http_client, fetch_chij_by_cid, merge_tokens, query_google_places,
    },
    url_security::{
        build_direct_review_url, extract_chij_from_html, extract_tokens, validate_google_maps_url,
    },
};

const CACHE_TTL_SECS: i64 = 2_592_000;

pub async fn resolve_maps_link(
    state: &AppState,
    raw_url: &str,
    hint_name: Option<&str>,
) -> Result<ResolvedGooglePlaceDto, ReviewStudioError> {
    let initial_url = validate_google_maps_url(raw_url)?;
    let cache_key = build_cache_key(initial_url.as_str());
    if let Some(pool) = state.redis.active_pool() {
        if let Some(cached_raw) = redis_get_bounded(&pool, &cache_key).await {
            if let Ok(cached) = serde_json::from_str::<ResolvedGooglePlaceDto>(&cached_raw) {
                return Ok(cached);
            }
        }
    }

    let mut canonical_url = initial_url.as_str().to_string();
    let mut tokens = extract_tokens(&initial_url);
    if tokens.direct_place_id.is_none() && tokens.direct_review_url_override.is_none() {
        let client = build_safe_http_client()?;
        if let Ok(resp) = client.get(initial_url.clone()).send().await {
            let final_url = resp.url().clone();
            if validate_google_maps_url(final_url.as_str()).is_ok() {
                canonical_url = final_url.as_str().to_string();
                merge_tokens(&mut tokens, extract_tokens(&final_url));
            }
            if tokens.direct_place_id.is_none() {
                let body_res: Result<String, _> = resp.text().await;
                if let Ok(body) = body_res {
                    tokens.direct_place_id =
                        extract_chij_from_html(&body, tokens.ftid_hex.as_deref());
                }
            }
        }
    }

    let mut cafe_name = tokens
        .place_name
        .clone()
        .filter(|s| !s.is_empty())
        .or_else(|| hint_name.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()))
        .unwrap_or_else(|| "Coffee Shop Anda".to_string());

    if let Some(override_url) = tokens.direct_review_url_override.clone() {
        let dto = ResolvedGooglePlaceDto {
            cafe_name,
            place_id: tokens
                .direct_place_id
                .unwrap_or_else(|| "GPAGE_REVIEW_LINK".to_string()),
            cid: tokens.cid_dec,
            direct_review_url: override_url,
            canonical_maps_url: canonical_url,
            latitude: tokens.latitude,
            longitude: tokens.longitude,
            rating: None,
            reviews_count: None,
            confidence: "exact_gpage_review".to_string(),
            source_tier: "direct_url".to_string(),
        };
        cache_dto(state, &cache_key, &dto).await;
        return Ok(dto);
    }

    let mut rating: Option<f32> = None;
    let mut reviews_count: Option<i32> = None;
    let mut source_tier = "direct_url".to_string();
    let mut place_id = tokens.direct_place_id.clone();

    if place_id.is_none() {
        if let Ok(api_key) = std::env::var("GOOGLE_MAPS_API_KEY") {
            if !api_key.trim().is_empty() {
                if let Some((pid, g_name, g_rating, g_cnt)) =
                    query_google_places(&api_key, &cafe_name, tokens.latitude, tokens.longitude)
                        .await
                {
                    place_id = Some(pid);
                    if !g_name.is_empty() {
                        cafe_name = g_name;
                    }
                    rating = g_rating;
                    reviews_count = g_cnt;
                    source_tier = "tier_a_places_api".to_string();
                }
            }
        }
    }

    if place_id.is_none() {
        if let (Some(lat), Some(lng)) = (tokens.latitude, tokens.longitude) {
            if let Ok(Some(row)) =
                review_scan_repo::find_radar_place_match(&state.pool, lat, lng, Some(&cafe_name))
                    .await
            {
                if let Some(ext_pid) = row.external_place_id {
                    place_id = Some(ext_pid);
                    rating = Some(row.rating);
                    reviews_count = Some(row.reviews_count);
                    source_tier = "tier_b_beans_radar_postgis".to_string();
                }
            }
        }
    }

    if place_id.is_none() {
        if let Some(cid) = tokens.cid_dec.as_deref() {
            if let Some(chij) = fetch_chij_by_cid(cid, tokens.ftid_hex.as_deref()).await {
                place_id = Some(chij);
                source_tier = "tier_c_cid_extractor".to_string();
            }
        }
    }

    let resolved_pid = place_id
        .or_else(|| tokens.cid_dec.clone().map(|c| format!("CID_{c}")))
        .ok_or(ReviewStudioError::PlaceIdNotFound)?;

    let (direct_review_url, confidence) = if resolved_pid.starts_with("ChIJ") {
        if source_tier == "direct_url" {
            source_tier = "tier_c_html_extractor".to_string();
        }
        (
            build_direct_review_url(&resolved_pid),
            "exact_place_id".to_string(),
        )
    } else if let Some(cid) = tokens.cid_dec.as_deref() {
        source_tier = "tier_c_cid_fallback".to_string();
        (
            format!("https://maps.google.com/?cid={cid}"),
            "cid_fallback".to_string(),
        )
    } else {
        return Err(ReviewStudioError::PlaceIdNotFound);
    };

    let dto = ResolvedGooglePlaceDto {
        cafe_name,
        place_id: resolved_pid,
        cid: tokens.cid_dec,
        direct_review_url,
        canonical_maps_url: canonical_url,
        latitude: tokens.latitude,
        longitude: tokens.longitude,
        rating,
        reviews_count,
        confidence,
        source_tier,
    };
    cache_dto(state, &cache_key, &dto).await;
    Ok(dto)
}

fn build_cache_key(normalized_url: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(normalized_url.as_bytes());
    format!("review:resolve:{}", hex::encode(hasher.finalize()))
}

async fn cache_dto(state: &AppState, key: &str, dto: &ResolvedGooglePlaceDto) {
    if let Some(pool) = state.redis.active_pool() {
        if let Ok(encoded) = serde_json::to_string(dto) {
            redis_set_ex_bounded(&pool, key, encoded, CACHE_TTL_SECS).await;
        }
    }
}
