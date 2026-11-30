use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use crate::{
    core::{
        error::{ApiResponse, AppResult},
        extractors::{AuthUser, ValidatedJson},
        AppState,
    },
    modules::live_brew::{
        address_cipher::encode_static_table_code,
        error::LiveBrewError,
        mirror_dto::{
            BrandedSeatResolutionDto, BusinessBrandingDto, CafeSeatDto, CreateSeatBatchRequest,
            CreateSeatRequest, PosOrderBindRequest, UpsertBrandingRequest,
        },
        mirror_models::slugify_livebrew_segment,
        mirror_protocol::CafeSeatKind,
        repositories::{branding_seat_repo, table_order_repo},
        services::{
            live_brew_access_guard,
            mirror_state_machine::{row_to_branding_dto, row_to_seat_dto},
            pos_order_sync_bridge,
            table_order_kds_service::ensure_default_branding,
        },
    },
};

pub async fn get_my_branding(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> AppResult<Json<ApiResponse<Option<BusinessBrandingDto>>>> {
    live_brew_access_guard::ensure_table_studio_access(&state, &claims).await?;
    let row = branding_seat_repo::fetch_branding_by_owner(&state.pool, claims.sub).await?;
    Ok(ApiResponse::ok(
        "Konfigurasi branding Live Brew Bisnis dimuat.",
        row.as_ref().map(row_to_branding_dto),
    ))
}

pub async fn upsert_my_branding(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    ValidatedJson(req): ValidatedJson<UpsertBrandingRequest>,
) -> AppResult<Json<ApiResponse<BusinessBrandingDto>>> {
    live_brew_access_guard::ensure_table_studio_access(&state, &claims).await?;
    let row = branding_seat_repo::upsert_branding(&state.pool, claims.sub, &req).await?;
    Ok(ApiResponse::ok(
        "Branding kafe & URL kustom Live Brew berhasil disimpan.",
        row_to_branding_dto(&row),
    ))
}

pub async fn list_my_seats(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> AppResult<Json<ApiResponse<Vec<CafeSeatDto>>>> {
    live_brew_access_guard::ensure_table_studio_access(&state, &claims).await?;
    let branding = ensure_default_branding(&state.pool, claims.sub, &claims.username).await?;
    let rows = branding_seat_repo::list_seats_for_store(&state.pool, branding.store_id).await?;
    let aggs = table_order_repo::fetch_seat_aggregates_for_store(&state.pool, branding.store_id).await?;
    let dtos = rows
        .iter()
        .map(|r| {
            let mut dto = row_to_seat_dto(r, &branding.cafe_slug);
            if let Some(&(items_cnt, proc_cnt, min_eta)) = aggs.get(&r.id) {
                dto.active_items_count = items_cnt;
                dto.active_processing_count = proc_cnt;
                dto.min_eta_target_server_ms = min_eta;
            }
            dto
        })
        .collect();
    Ok(ApiResponse::ok("Daftar meja & kursi kafe berhasil dimuat.", dtos))
}

pub async fn create_seat(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    ValidatedJson(req): ValidatedJson<CreateSeatRequest>,
) -> AppResult<(StatusCode, Json<ApiResponse<CafeSeatDto>>)> {
    let (_, _, max_seats) = live_brew_access_guard::ensure_table_studio_access(&state, &claims).await?;
    let branding = ensure_default_branding(&state.pool, claims.sub, &claims.username).await?;
    live_brew_access_guard::ensure_seat_quota(&state.pool, branding.store_id, 1, max_seats).await?;
    let slug = slugify_livebrew_segment(
        req.seat_slug.as_deref().unwrap_or(&req.seat_label),
        48,
    );
    let seq_seed: u64 = (chrono::Utc::now().timestamp_micros().unsigned_abs() % 80_000_000_000) + 100;
    let fallback_code = encode_static_table_code(seq_seed, state.config.jwt_secret_str());

    let row = branding_seat_repo::create_or_upsert_seat(
        &state.pool,
        branding.store_id,
        req.seat_kind.unwrap_or(CafeSeatKind::Meja),
        &req.seat_label,
        &slug,
        req.zone_area.as_deref().unwrap_or("Main Area"),
        req.capacity_persons.unwrap_or(2),
        &fallback_code,
    )
    .await?;

    Ok(ApiResponse::created(
        "Barcode meja/kursi kustom berhasil dibuat.",
        row_to_seat_dto(&row, &branding.cafe_slug),
    ))
}

pub async fn create_seat_batch(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    ValidatedJson(req): ValidatedJson<CreateSeatBatchRequest>,
) -> AppResult<(StatusCode, Json<ApiResponse<Vec<CafeSeatDto>>>)> {
    let (_, _, max_seats) = live_brew_access_guard::ensure_table_studio_access(&state, &claims).await?;
    let start = req.start_number.max(1);
    let end = req.end_number.min(start.saturating_add(49));
    if end < start {
        return Err(LiveBrewError::SeatSlugConflict("Rentang nomor tidak valid".into()).into());
    }
    let branding = ensure_default_branding(&state.pool, claims.sub, &claims.username).await?;
    let batch_len = usize::try_from((end - start) + 1).unwrap_or(1);
    live_brew_access_guard::ensure_seat_quota(&state.pool, branding.store_id, batch_len, max_seats).await?;
    let kind = req.seat_kind.unwrap_or(CafeSeatKind::Meja);
    let zone = req.zone_area.as_deref().unwrap_or("Main Area");
    let cap = req.capacity_persons.unwrap_or(2);

    let mut created = Vec::new();
    let base_seed = chrono::Utc::now().timestamp_micros().unsigned_abs() % 70_000_000_000;
    for (idx, num) in (start..=end).enumerate() {
        let label = format!("{} {:02}", req.prefix.trim(), num);
        let slug = slugify_livebrew_segment(&label, 48);
        let code = encode_static_table_code(
            base_seed + (idx as u64) + 10,
            state.config.jwt_secret_str(),
        );
        let row = branding_seat_repo::create_or_upsert_seat(
            &state.pool,
            branding.store_id,
            kind,
            &label,
            &slug,
            zone,
            cap,
            &code,
        )
        .await?;
        created.push(row_to_seat_dto(&row, &branding.cafe_slug));
    }

    Ok(ApiResponse::created(
        format!("{} barcode meja/kursi siap cetak berhasil dibuat.", created.len()),
        created,
    ))
}

pub async fn bind_pos_order_to_seat(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    ValidatedJson(req): ValidatedJson<PosOrderBindRequest>,
) -> AppResult<Json<ApiResponse<BrandedSeatResolutionDto>>> {
    live_brew_access_guard::ensure_table_studio_access(&state, &claims).await?;
    let resolution =
        pos_order_sync_bridge::bind_pos_order_to_seat(&state, claims.sub, &req).await?;
    Ok(ApiResponse::ok(
        "Pesanan POS berhasil disinkronkan secara real-time ke barcode meja.",
        resolution,
    ))
}

pub async fn delete_seat(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(seat_id): Path<Uuid>,
) -> AppResult<Json<ApiResponse<bool>>> {
    live_brew_access_guard::ensure_table_studio_access(&state, &claims).await?;
    let Some(branding) = branding_seat_repo::fetch_branding_by_owner(&state.pool, claims.sub).await?
    else {
        return Err(LiveBrewError::SeatNotFound(seat_id.to_string()).into());
    };
    let deleted =
        branding_seat_repo::deactivate_seat(&state.pool, branding.store_id, seat_id).await?;
    if !deleted {
        return Err(LiveBrewError::SeatNotFound(seat_id.to_string()).into());
    }
    Ok(ApiResponse::ok("Barcode meja/kursi berhasil dihapus.", true))
}
