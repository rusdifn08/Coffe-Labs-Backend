use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::modules::business_radar::{
    dto::UpsertBusinessRadarRequest,
    error::BusinessRadarError,
    repositories::business_radar_repo::find_owner_listing,
};

pub struct ResolvedUpsertSpatial {
    pub slug: String,
    pub h3_res7: i64,
    pub h3_res9: i64,
    pub timezone: String,
    pub sells_roast_beans: bool,
    pub serves_cafe: bool,
    pub radar_kind: String,
    pub has_v60: bool,
    pub rating: Option<f32>,
    pub reviews_count: Option<i32>,
    pub google_place_id: Option<String>,
}

const CLAIM_UPDATE_SQL: &str = r#"UPDATE coffee_radar_places SET
       owner_business_user_id = $2, name = $3, category = $4::coffee_place_category,
       latitude = $5, longitude = $6, location = ST_SetSRID(ST_MakePoint($6, $5), 4326)::geography,
       h3_res7 = $7, h3_res9 = $8, full_address = $9, district_kecamatan = $10,
       city_kabupaten = $11, province = $12, timezone = $13, sells_roast_beans = $14,
       has_manual_brew_v60 = $15, opening_hours_json = $16, is_24_hours = $17,
       whatsapp_number = $18, instagram_handle = $19, website_url = $20, google_maps_url = $21,
       thumbnail_url = COALESCE($22, thumbnail_url), is_verified_partner = TRUE,
       is_business_priority = $23, priority_boost_radius_km = $24,
       enable_cafe_radar_priority = $25, enable_beans_radar_priority = $26,
       priority_badge_label = $27, logo_url = COALESCE($28, logo_url),
       logo_cloudinary_public_id = COALESCE($29, logo_cloudinary_public_id),
       logo_blurhash = COALESCE($30, logo_blurhash), gallery_photos_json = $31,
       featured_menus_json = $32, highlights_tags_json = $33, custom_tagline = $34,
       app_visitor_promo_text = $35, google_review_place_id = COALESCE($36, google_review_place_id),
       description_about = $37, rating = COALESCE($38, rating), reviews_count = COALESCE($39, reviews_count),
       serves_cafe = $40, radar_kind = $41::radar_place_kind,
       updated_at = NOW()
   WHERE id = $1 RETURNING id"#;

const UPSERT_NEW_SQL: &str = r#"INSERT INTO coffee_radar_places (
       id, owner_business_user_id, external_source, slug, name, category,
       latitude, longitude, location, h3_res7, h3_res9, full_address, district_kecamatan,
       city_kabupaten, province, timezone, sells_roast_beans, has_manual_brew_v60,
       opening_hours_json, is_24_hours, whatsapp_number, instagram_handle, website_url,
       google_maps_url, thumbnail_url, is_verified_partner, is_active,
       is_business_priority, priority_boost_radius_km, enable_cafe_radar_priority,
       enable_beans_radar_priority, priority_badge_label, logo_url, logo_cloudinary_public_id,
       logo_blurhash, gallery_photos_json, featured_menus_json, highlights_tags_json,
       custom_tagline, app_visitor_promo_text, google_review_place_id, description_about,
       rating, reviews_count, serves_cafe, radar_kind
   ) VALUES (
       $1, $2, 'COFFEELABS_BIZ_RADAR', $42, $3, $4::coffee_place_category,
       $5, $6, ST_SetSRID(ST_MakePoint($6, $5), 4326)::geography, $7, $8, $9, $10,
       $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, TRUE, TRUE,
       $23, $24, $25, $26, $27, $28, $29, $30, $31, $32, $33, $34, $35, $36, $37,
       COALESCE($38, 4.9), COALESCE($39, 1), $40, $41::radar_place_kind
   )
   ON CONFLICT (owner_business_user_id) DO UPDATE SET
       name = EXCLUDED.name, category = EXCLUDED.category, latitude = EXCLUDED.latitude,
       longitude = EXCLUDED.longitude, location = EXCLUDED.location, h3_res7 = EXCLUDED.h3_res7,
       h3_res9 = EXCLUDED.h3_res9, full_address = EXCLUDED.full_address,
       district_kecamatan = EXCLUDED.district_kecamatan, city_kabupaten = EXCLUDED.city_kabupaten,
       province = EXCLUDED.province, timezone = EXCLUDED.timezone,
       sells_roast_beans = EXCLUDED.sells_roast_beans, has_manual_brew_v60 = EXCLUDED.has_manual_brew_v60,
       opening_hours_json = EXCLUDED.opening_hours_json, is_24_hours = EXCLUDED.is_24_hours,
       whatsapp_number = EXCLUDED.whatsapp_number, instagram_handle = EXCLUDED.instagram_handle,
       website_url = EXCLUDED.website_url, google_maps_url = EXCLUDED.google_maps_url,
       thumbnail_url = COALESCE(EXCLUDED.thumbnail_url, coffee_radar_places.thumbnail_url),
       is_business_priority = EXCLUDED.is_business_priority,
       priority_boost_radius_km = EXCLUDED.priority_boost_radius_km,
       enable_cafe_radar_priority = EXCLUDED.enable_cafe_radar_priority,
       enable_beans_radar_priority = EXCLUDED.enable_beans_radar_priority,
       priority_badge_label = EXCLUDED.priority_badge_label,
       serves_cafe = EXCLUDED.serves_cafe,
       radar_kind = EXCLUDED.radar_kind,
       logo_url = COALESCE(EXCLUDED.logo_url, coffee_radar_places.logo_url),
       logo_cloudinary_public_id = COALESCE(EXCLUDED.logo_cloudinary_public_id, coffee_radar_places.logo_cloudinary_public_id),
       logo_blurhash = COALESCE(EXCLUDED.logo_blurhash, coffee_radar_places.logo_blurhash),
       gallery_photos_json = EXCLUDED.gallery_photos_json,
       featured_menus_json = EXCLUDED.featured_menus_json,
       highlights_tags_json = EXCLUDED.highlights_tags_json,
       custom_tagline = EXCLUDED.custom_tagline,
       app_visitor_promo_text = EXCLUDED.app_visitor_promo_text,
       google_review_place_id = COALESCE(EXCLUDED.google_review_place_id, coffee_radar_places.google_review_place_id),
       description_about = EXCLUDED.description_about,
       updated_at = NOW()
   RETURNING id"#;

pub async fn upsert_or_claim_place(
    pool: &PgPool,
    owner_user_id: Uuid,
    req: &UpsertBusinessRadarRequest,
    sp: &ResolvedUpsertSpatial,
) -> Result<Uuid, BusinessRadarError> {
    let gallery_json = serde_json::to_value(&req.gallery_photos).unwrap_or_else(|_| json!([]));
    let menus_json = serde_json::to_value(&req.featured_menus).unwrap_or_else(|_| json!([]));
    let tags_json = serde_json::to_value(&req.highlights_tags).unwrap_or_else(|_| json!([]));
    let hours_json = req.opening_hours_json.clone().unwrap_or_else(|| {
        json!({"mon":[["08:00","22:00"]],"tue":[["08:00","22:00"]],"wed":[["08:00","22:00"]],"thu":[["08:00","22:00"]],"fri":[["08:00","22:00"]],"sat":[["08:00","22:00"]],"sun":[["08:00","22:00"]]})
    });
    let primary_thumb = req.gallery_photos.first().map(|p| p.url.clone()).or_else(|| req.logo_url.clone());
    let badge_label: String = req.priority_badge_label.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("Rekomendasi").chars().take(36).collect();

    let target_id = if let Some(cid) = req.claim_existing_place_id {
        let holder = sqlx::query_scalar::<_, Option<Uuid>>(
            "SELECT owner_business_user_id FROM coffee_radar_places WHERE id = $1 AND is_active = TRUE",
        )
        .bind(cid)
        .fetch_optional(pool)
        .await?
        .ok_or(BusinessRadarError::NotFound)?;
        if let Some(existing_owner) = holder {
            if existing_owner != owner_user_id {
                return Err(BusinessRadarError::PlaceAlreadyClaimed);
            }
        }
        sqlx::query("UPDATE coffee_radar_places SET owner_business_user_id = NULL WHERE owner_business_user_id = $1 AND id != $2")
            .bind(owner_user_id).bind(cid).execute(pool).await?;
        cid
    } else {
        find_owner_listing(pool, owner_user_id).await?.map(|r| r.id).unwrap_or_else(Uuid::now_v7)
    };

    let sql = if req.claim_existing_place_id.is_some() { CLAIM_UPDATE_SQL } else { UPSERT_NEW_SQL };
    let mut q = sqlx::query_scalar::<_, Uuid>(sql)
        .bind(target_id).bind(owner_user_id).bind(req.name.trim()).bind(req.category.trim().to_ascii_uppercase())
        .bind(req.latitude).bind(req.longitude).bind(sp.h3_res7).bind(sp.h3_res9)
        .bind(req.full_address.trim()).bind(req.district_kecamatan.trim()).bind(req.city_kabupaten.trim())
        .bind(req.province.trim()).bind(&sp.timezone).bind(sp.sells_roast_beans).bind(sp.has_v60)
        .bind(hours_json).bind(req.is_24_hours).bind(req.whatsapp_number.as_deref())
        .bind(req.instagram_handle.as_deref()).bind(req.website_url.as_deref()).bind(req.google_maps_url.as_deref())
        .bind(primary_thumb).bind(req.is_business_priority).bind(req.priority_boost_radius_km.clamp(5.0, 10.0))
        .bind(req.enable_cafe_radar_priority).bind(req.enable_beans_radar_priority).bind(&badge_label)
        .bind(req.logo_url.as_deref()).bind(req.logo_cloudinary_public_id.as_deref()).bind(req.logo_blurhash.as_deref())
        .bind(gallery_json).bind(menus_json).bind(tags_json).bind(req.custom_tagline.as_deref())
        .bind(req.app_visitor_promo_text.as_deref()).bind(sp.google_place_id.as_deref()).bind(req.description_about.trim())
        .bind(sp.rating).bind(sp.reviews_count)
        .bind(sp.serves_cafe).bind(&sp.radar_kind);
    if req.claim_existing_place_id.is_none() {
        q = q.bind(&sp.slug);
    }
    let saved_id = q.fetch_one(pool).await?;
    Ok(saved_id)
}
