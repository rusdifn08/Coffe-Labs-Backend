use sqlx::PgPool;
use strsim::jaro_winkler;
use uuid::Uuid;

use crate::modules::review_studio::{
    error::ReviewStudioError,
    models::{RadarPlaceMatchRow, ScanDailyStatRow},
};

pub async fn find_radar_place_match(
    pool: &PgPool,
    lat: f64,
    lng: f64,
    hint_name: Option<&str>,
) -> Result<Option<RadarPlaceMatchRow>, ReviewStudioError> {
    let rows = sqlx::query_as::<_, RadarPlaceMatchRow>(
        r#"SELECT name, external_place_id, latitude, longitude, rating, reviews_count
           FROM coffee_radar_places
           WHERE is_active = TRUE
             AND external_place_id LIKE 'ChIJ%'
             AND ST_DWithin(
                 location,
                 ST_SetSRID(ST_MakePoint($1, $2), 4326)::geography,
                 120.0
             )
           ORDER BY ST_Distance(
               location,
               ST_SetSRID(ST_MakePoint($1, $2), 4326)::geography
           ) ASC
           LIMIT 10"#,
    )
    .bind(lng)
    .bind(lat)
    .fetch_all(pool)
    .await?;

    let normalized_hint = hint_name.unwrap_or("").trim().to_ascii_lowercase();
    if normalized_hint.is_empty() {
        return Ok(rows.into_iter().next());
    }
    let mut best: Option<(f64, RadarPlaceMatchRow)> = None;
    for row in rows {
        let score = jaro_winkler(&row.name.to_ascii_lowercase(), &normalized_hint);
        if score >= 0.72 && best.as_ref().map(|b| score > b.0).unwrap_or(true) {
            best = Some((score, row));
        }
    }
    Ok(best.map(|b| b.1))
}

pub async fn find_active_by_short_code(
    pool: &PgPool,
    short_code: &str,
) -> Result<Option<(Uuid, String)>, ReviewStudioError> {
    Ok(sqlx::query_as::<_, (Uuid, String)>(
        "SELECT id, direct_review_url FROM google_review_qr_cards WHERE short_code = $1 AND is_active = TRUE LIMIT 1",
    )
    .bind(short_code.trim())
    .fetch_optional(pool)
    .await?)
}

pub async fn increment_scan_stats(pool: &PgPool, card_id: Uuid) -> Result<(), ReviewStudioError> {
    let today = chrono::Utc::now().date_naive();
    let _ = sqlx::query(
        "UPDATE google_review_qr_cards SET total_scans_count = total_scans_count + 1, last_scanned_at = NOW() WHERE id = $1",
    )
    .bind(card_id)
    .execute(pool)
    .await?;
    let _ = sqlx::query(
        r#"INSERT INTO google_review_scan_daily_stats (card_id, scan_date, scans_count)
           VALUES ($1, $2, 1)
           ON CONFLICT (card_id, scan_date) DO UPDATE SET scans_count = google_review_scan_daily_stats.scans_count + 1"#,
    )
    .bind(card_id)
    .bind(today)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn list_daily_stats(
    pool: &PgPool,
    card_id: Uuid,
) -> Result<Vec<ScanDailyStatRow>, ReviewStudioError> {
    Ok(sqlx::query_as::<_, ScanDailyStatRow>(
        "SELECT scan_date, scans_count FROM google_review_scan_daily_stats WHERE card_id = $1 ORDER BY scan_date DESC LIMIT 30",
    )
    .bind(card_id)
    .fetch_all(pool)
    .await?)
}
