use regex::Regex;
use reqwest::Url;
use std::net::IpAddr;
use std::sync::LazyLock;

use super::error::ReviewStudioError;

const ALLOWED_GOOGLE_HOSTS: &[&str] = &[
    "maps.app.goo.gl",
    "goo.gl",
    "google.com",
    "www.google.com",
    "maps.google.com",
    "g.page",
    "search.google.com",
];

static RE_PLACE_SEGMENT: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"/maps/place/([^/@?#]+)").ok());
static RE_AT_COORDS: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"@(-?\d+\.\d+),(-?\d+\.\d+)").ok());
static RE_3D4D_COORDS: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"!3d(-?\d+\.\d+)!4d(-?\d+\.\d+)").ok());
static RE_FTID: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(0x[0-9a-fA-F]+):(0x[0-9a-fA-F]+)").ok());
static RE_CHIJ: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"\b(ChIJ[A-Za-z0-9_-]{18,40})\b").ok());
static RE_GPAGE_REVIEW: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^/r/([A-Za-z0-9_-]+)/review/?$").ok());

#[derive(Debug, Default, Clone)]
pub struct ParsedMapsTokens {
    pub direct_place_id: Option<String>,
    pub direct_review_url_override: Option<String>,
    pub place_name: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub ftid_hex: Option<String>,
    pub cid_dec: Option<String>,
}

pub fn validate_google_maps_url(raw: &str) -> Result<Url, ReviewStudioError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return Err(ReviewStudioError::InvalidGoogleMapsUrl(
            "Tautan kosong atau terlalu panjang.".into(),
        ));
    }
    let parsed = Url::parse(trimmed)
        .map_err(|_| ReviewStudioError::InvalidGoogleMapsUrl("Format URL tidak valid.".into()))?;
    if parsed.scheme() != "https" {
        return Err(ReviewStudioError::SsrfHostBlocked(
            "Hanya protokol HTTPS yang diizinkan.".into(),
        ));
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| ReviewStudioError::InvalidGoogleMapsUrl("Host tidak ditemukan.".into()))?
        .to_ascii_lowercase();
    if host.parse::<IpAddr>().is_ok() || host == "localhost" {
        return Err(ReviewStudioError::SsrfHostBlocked(host));
    }
    if !ALLOWED_GOOGLE_HOSTS.iter().any(|allowed| host == *allowed) {
        return Err(ReviewStudioError::SsrfHostBlocked(host));
    }
    Ok(parsed)
}

pub fn extract_tokens(url: &Url) -> ParsedMapsTokens {
    let mut out = ParsedMapsTokens::default();
    let full = url.as_str();
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();

    for (k, v) in url.query_pairs() {
        let kl = k.to_ascii_lowercase();
        if (kl == "placeid" || kl == "query_place_id") && v.starts_with("ChIJ") {
            out.direct_place_id = Some(v.into_owned());
        } else if kl == "cid" && v.chars().all(|c| c.is_ascii_digit()) && !v.is_empty() {
            out.cid_dec = Some(v.into_owned());
        } else if (kl == "q" || kl == "query") && out.place_name.is_none() {
            let trimmed = v.trim();
            if !trimmed.is_empty() && !trimmed.contains("http") {
                out.place_name = Some(trimmed.to_string());
            }
        }
    }

    if host == "g.page" {
        if let Some(re) = RE_GPAGE_REVIEW.as_ref() {
            if re.is_match(url.path()) {
                out.direct_review_url_override = Some(full.to_string());
            }
        }
    }

    if let Some(cap) = RE_PLACE_SEGMENT.as_ref().and_then(|re| re.captures(url.path())) {
        if let Some(m) = cap.get(1) {
            let decoded = percent_decode_plus(m.as_str());
            if !decoded.trim().is_empty() {
                out.place_name = Some(decoded.trim().to_string());
            }
        }
    }

    if let Some(cap) = RE_3D4D_COORDS
        .as_ref()
        .and_then(|re| re.captures(full))
        .or_else(|| RE_AT_COORDS.as_ref().and_then(|re| re.captures(full)))
    {
        out.latitude = cap.get(1).and_then(|m| m.as_str().parse::<f64>().ok());
        out.longitude = cap.get(2).and_then(|m| m.as_str().parse::<f64>().ok());
    }

    if let Some(cap) = RE_FTID.as_ref().and_then(|re| re.captures(full)) {
        if let (Some(h1), Some(h2)) = (cap.get(1), cap.get(2)) {
            out.ftid_hex = Some(format!("{}:{}", h1.as_str(), h2.as_str()));
            if out.cid_dec.is_none() {
                let raw_hex = h2.as_str().trim_start_matches("0x");
                if let Ok(cid_u64) = u64::from_str_radix(raw_hex, 16) {
                    out.cid_dec = Some(cid_u64.to_string());
                }
            }
        }
    }

    out
}

pub fn build_direct_review_url(place_id: &str) -> String {
    format!(
        "https://search.google.com/local/writereview?placeid={}",
        place_id.trim()
    )
}

pub fn extract_chij_from_html(body: &str, ftid: Option<&str>) -> Option<String> {
    if let Some(ft) = ftid {
        if let Some(pos) = body.find(ft) {
            let start = pos.saturating_sub(800);
            let end = (pos + 2400).min(body.len());
            if let Some(slice) = body.get(start..end) {
                if let Some(cap) = RE_CHIJ.as_ref().and_then(|re| re.captures(slice)) {
                    return cap.get(1).map(|m| m.as_str().to_string());
                }
            }
        }
    }
    RE_CHIJ
        .as_ref()
        .and_then(|re| re.captures(body))
        .and_then(|cap| cap.get(1).map(|m| m.as_str().to_string()))
}

fn percent_decode_plus(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h1 = char::from(bytes[i + 1]).to_digit(16);
            let h2 = char::from(bytes[i + 2]).to_digit(16);
            if let (Some(a), Some(b)) = (h1, h2) {
                out.push(((a * 16) + b) as u8);
                i += 3;
                continue;
            }
            out.push(bytes[i]);
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
