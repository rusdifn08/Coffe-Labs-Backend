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
        mirror_dto::{BrandedSeatResolutionDto, LiveSessionMirrorSnapshot},
        services::{live_brew_access_guard, table_brew_bridge_service, table_order_kds_service},
        table_order_dto::{
            AddTableOrderRequest, BusinessWorkspaceDto, StartItemLiveBrewRequest,
            TableLiveOrderDto, TableOrderItemDto, UpdateOrderItemRequest,
        },
    },
};

pub async fn get_business_workspace(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> AppResult<Json<ApiResponse<BusinessWorkspaceDto>>> {
    live_brew_access_guard::ensure_table_studio_access(&state, &claims).await?;
    let ws =
        table_order_kds_service::get_business_workspace(&state, claims.sub, &claims.username)
            .await?;
    Ok(ApiResponse::ok("Workspace Live Brew & Meja berhasil dimuat.", ws))
}

pub async fn list_table_orders(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> AppResult<Json<ApiResponse<Vec<TableLiveOrderDto>>>> {
    live_brew_access_guard::ensure_table_studio_access(&state, &claims).await?;
    let ws =
        table_order_kds_service::get_business_workspace(&state, claims.sub, &claims.username)
            .await?;
    Ok(ApiResponse::ok(
        "Daftar pesanan meja berhasil dimuat.",
        ws.active_orders,
    ))
}

pub async fn add_seat_order_items(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(seat_id): Path<Uuid>,
    ValidatedJson(req): ValidatedJson<AddTableOrderRequest>,
) -> AppResult<(StatusCode, Json<ApiResponse<TableLiveOrderDto>>)> {
    live_brew_access_guard::ensure_table_studio_access(&state, &claims).await?;
    let order =
        table_order_kds_service::add_items_to_seat_order(&state, claims.sub, seat_id, &req)
            .await?;
    Ok(ApiResponse::created(
        "Pesanan meja berhasil ditambahkan & disiarkan ke pelanggan.",
        order,
    ))
}

pub async fn update_order_item(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(item_id): Path<Uuid>,
    ValidatedJson(req): ValidatedJson<UpdateOrderItemRequest>,
) -> AppResult<Json<ApiResponse<TableOrderItemDto>>> {
    live_brew_access_guard::ensure_table_studio_access(&state, &claims).await?;
    let updated =
        table_order_kds_service::update_order_item(&state, claims.sub, item_id, &req).await?;
    Ok(ApiResponse::ok(
        "Status & estimasi item pesanan diperbarui secara live.",
        updated,
    ))
}

pub async fn cancel_order_item(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(item_id): Path<Uuid>,
) -> AppResult<Json<ApiResponse<bool>>> {
    live_brew_access_guard::ensure_table_studio_access(&state, &claims).await?;
    let ok = table_order_kds_service::cancel_order_item(&state, claims.sub, item_id).await?;
    Ok(ApiResponse::ok("Item pesanan dibatalkan.", ok))
}

pub async fn start_live_brew_for_item(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(item_id): Path<Uuid>,
    Json(req): Json<StartItemLiveBrewRequest>,
) -> AppResult<(StatusCode, Json<ApiResponse<LiveSessionMirrorSnapshot>>)> {
    live_brew_access_guard::ensure_table_studio_access(&state, &claims).await?;
    let snap = table_brew_bridge_service::start_live_brew_for_item(
        &state,
        claims.sub,
        &claims.username,
        item_id,
        &req,
    )
    .await?;
    Ok(ApiResponse::created(
        "Sesi Live Brew meja dimulai & terhubung ke item pesanan.",
        snap,
    ))
}

pub async fn clear_seat(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(seat_id): Path<Uuid>,
) -> AppResult<Json<ApiResponse<BrandedSeatResolutionDto>>> {
    live_brew_access_guard::ensure_table_studio_access(&state, &claims).await?;
    let res = table_brew_bridge_service::clear_seat(&state, claims.sub, seat_id).await?;
    Ok(ApiResponse::ok(
        "Meja berhasil dikosongkan & disiapkan untuk tamu berikutnya.",
        res,
    ))
}
