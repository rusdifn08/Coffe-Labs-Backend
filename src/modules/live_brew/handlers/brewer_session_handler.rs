use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use crate::{
    core::{
        error::{ApiResponse, AppError, AppResult},
        extractors::{AuthUser, ValidatedJson},
        AppState,
    },
    modules::live_brew::{
        error::LiveBrewError,
        handlers::brewer_ws_loop::apply_and_broadcast_command,
        mirror_dto::{CreateRealMirrorSessionRequest, LiveSessionMirrorSnapshot},
        mirror_protocol::BrewerMirrorCommand,
        repositories::{branding_seat_repo, real_mirror_session_repo},
        services::{
            live_brew_access_guard,
            mirror_state_machine::row_to_mirror_snapshot,
            seat_resolution_service,
        },
    },
};

pub use crate::modules::live_brew::handlers::brewer_ws_loop::brewer_mirror_ws_upgrade;

pub async fn create_real_mirror_session(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    ValidatedJson(req): ValidatedJson<CreateRealMirrorSessionRequest>,
) -> AppResult<(StatusCode, Json<ApiResponse<LiveSessionMirrorSnapshot>>)> {
    let (tier, role) = live_brew_access_guard::ensure_broadcast_access(&state, &claims).await?;
    let cfg = state.admin_control.load_snapshot().live_brew_config.clone();
    if req.seat_id.is_some() && !cfg.can_access_table_studio(&role, &tier) {
        return Err(AppError::Forbidden(
            "Menghubungkan siaran ke QR Meja Kafe memerlukan tier akses Studio Meja dari Admin."
                .to_string(),
        ));
    }

    let branding = branding_seat_repo::fetch_branding_by_owner(&state.pool, claims.sub).await?;
    let is_business = branding.is_some() || cfg.can_access_table_studio(&role, &tier);
    let store_id = branding.as_ref().map(|b| b.store_id);

    let seat_slug_pair = match (&branding, req.seat_id) {
        (Some(b), Some(sid)) => branding_seat_repo::fetch_seat_by_id(&state.pool, sid)
            .await?
            .map(|s| (b.cafe_slug.clone(), s.seat_slug)),
        _ => None,
    };

    let row = real_mirror_session_repo::create_real_session(
        &state.pool,
        claims.sub,
        &claims.username,
        &req,
        state.config.jwt_secret_str(),
        is_business,
        store_id,
    )
    .await?;

    let branded_ref = seat_slug_pair.as_ref().map(|(c, s)| (c.as_str(), s.as_str()));
    let snap = row_to_mirror_snapshot(&row, branded_ref, 0);
    state.live_brew_hub.mirror_hub.publish_snapshot(snap.clone());

    Ok(ApiResponse::created(
        "Sesi Live Brew Real-Time 1:1 aktif & siap dibagikan.",
        snap,
    ))
}

pub async fn dispatch_brewer_command_rest(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(session_id): Path<Uuid>,
    Json(cmd): Json<BrewerMirrorCommand>,
) -> AppResult<Json<ApiResponse<LiveSessionMirrorSnapshot>>> {
    let updated =
        apply_and_broadcast_command(&state, claims.sub, &claims.role, session_id, cmd).await?;
    Ok(ApiResponse::ok("State Live Brew 1:1 diperbarui.", updated))
}

pub async fn end_real_mirror_session(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(session_id): Path<Uuid>,
) -> AppResult<Json<ApiResponse<bool>>> {
    let row = real_mirror_session_repo::fetch_by_id(&state.pool, session_id)
        .await?
        .ok_or_else(|| LiveBrewError::SessionNotFound(session_id.to_string()))?;

    if row.brewer_user_id != claims.sub && !claims.role.eq_ignore_ascii_case("admin") {
        return Err(LiveBrewError::UnauthorizedBarista.into());
    }

    real_mirror_session_repo::archive_session(&state.pool, session_id).await?;
    state.live_brew_hub.mirror_hub.remove_cached_session(session_id);

    if let (Some(store_id), Some(seat_id)) = (row.store_id, row.seat_id) {
        if let (Ok(Some(branding)), Ok(Some(seat))) = (
            branding_seat_repo::fetch_branding_by_store(&state.pool, store_id).await,
            branding_seat_repo::fetch_seat_by_id(&state.pool, seat_id).await,
        ) {
            if let Ok(res) = seat_resolution_service::build_seat_resolution(
                &state.pool,
                &state.live_brew_hub.mirror_hub,
                &branding,
                &seat,
            )
            .await
            {
                state
                    .live_brew_hub
                    .mirror_hub
                    .publish_seat_update(seat_id, res);
            }
        }
    }

    Ok(ApiResponse::ok("Sesi siaran Live Brew berhasil diakhiri.", true))
}
