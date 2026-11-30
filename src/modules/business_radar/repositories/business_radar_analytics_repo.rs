use sqlx::PgPool;
use uuid::Uuid;

use crate::modules::business_radar::{
    dto::BusinessRadarRoiDto,
    error::BusinessRadarError,
    models::BusinessRadarRoiAggregateRow,
};

pub async fn fetch_30d_roi(
    pool: &PgPool,
    place_id: Uuid,
) -> Result<BusinessRadarRoiDto, BusinessRadarError> {
    let row = sqlx::query_as::<_, BusinessRadarRoiAggregateRow>(
        r#"SELECT
               COALESCE(SUM(impressions_count), 0)::bigint AS impressions_count,
               COALESCE(SUM(detail_clicks_count), 0)::bigint AS detail_clicks_count,
               COALESCE(SUM(route_clicks_count), 0)::bigint AS route_clicks_count,
               COALESCE(SUM(whatsapp_clicks_count), 0)::bigint AS whatsapp_clicks_count
           FROM business_radar_daily_analytics
           WHERE place_id = $1 AND stat_date >= (CURRENT_DATE - INTERVAL '30 days')"#,
    )
    .bind(place_id)
    .fetch_one(pool)
    .await?;

    Ok(BusinessRadarRoiDto {
        impressions_30d: row.impressions_count,
        detail_clicks_30d: row.detail_clicks_count,
        route_clicks_30d: row.route_clicks_count,
        whatsapp_clicks_30d: row.whatsapp_clicks_count,
    })
}

pub async fn upsert_daily_event(
    pool: &PgPool,
    place_id: Uuid,
    event_kind: &str,
) -> Result<(), BusinessRadarError> {
    let (imp, det, rte, wa) = match event_kind {
        "IMPRESSION" => (1i32, 0, 0, 0),
        "DETAIL_CLICK" => (0, 1i32, 0, 0),
        "ROUTE_CLICK" => (0, 0, 1i32, 0),
        "WA_CLICK" => (0, 0, 0, 1i32),
        _ => return Ok(()),
    };

    sqlx::query(
        r#"INSERT INTO business_radar_daily_analytics (
               place_id, stat_date, impressions_count, detail_clicks_count,
               route_clicks_count, whatsapp_clicks_count
           ) VALUES ($1, CURRENT_DATE, $2, $3, $4, $5)
           ON CONFLICT (place_id, stat_date) DO UPDATE SET
               impressions_count = business_radar_daily_analytics.impressions_count + EXCLUDED.impressions_count,
               detail_clicks_count = business_radar_daily_analytics.detail_clicks_count + EXCLUDED.detail_clicks_count,
               route_clicks_count = business_radar_daily_analytics.route_clicks_count + EXCLUDED.route_clicks_count,
               whatsapp_clicks_count = business_radar_daily_analytics.whatsapp_clicks_count + EXCLUDED.whatsapp_clicks_count,
               updated_at = NOW()"#,
    )
    .bind(place_id)
    .bind(imp)
    .bind(det)
    .bind(rte)
    .bind(wa)
    .execute(pool)
    .await?;
    Ok(())
}
