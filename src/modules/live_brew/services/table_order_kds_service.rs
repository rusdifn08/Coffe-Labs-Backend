use chrono::Utc;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    core::AppState,
    modules::live_brew::{
        error::LiveBrewError,
        mirror_dto::UpsertBrandingRequest,
        mirror_models::{slugify_livebrew_segment, BusinessBrandingRow},
        repositories::{branding_seat_repo, table_order_repo},
        services::{
            mirror_state_machine::{row_to_branding_dto, row_to_seat_dto},
            table_brew_bridge_service::broadcast_seat_aggregate,
        },
        table_order_dto::{
            AddTableOrderRequest, BusinessWorkspaceDto, TableLiveOrderDto, TableOrderItemDto,
            TableOrderItemStatus, UpdateOrderItemRequest,
        },
    },
};

pub async fn ensure_default_branding(
    pool: &PgPool,
    owner_id: Uuid,
    username: &str,
) -> Result<BusinessBrandingRow, LiveBrewError> {
    if let Some(existing) = branding_seat_repo::fetch_branding_by_owner(pool, owner_id).await? {
        return Ok(existing);
    }
    let slug = slugify_livebrew_segment(&format!("cafe-{username}"), 64);
    let req = UpsertBrandingRequest {
        cafe_slug: slug,
        cafe_display_name: format!("{username} Coffee Bar"),
        logo_cloudinary_url: None,
        logo_cloudinary_public_id: None,
        primary_color_hex: Some("#12100E".to_string()),
        accent_color_hex: Some("#D4A373".to_string()),
        welcome_message: None,
        wifi_ssid: None,
        wifi_password: None,
        instagram_handle: None,
        show_pos_queue_position: Some(true),
        show_live_bean_details: Some(true),
    };
    branding_seat_repo::upsert_branding(pool, owner_id, &req).await
}

pub async fn get_business_workspace(
    state: &AppState,
    owner_id: Uuid,
    username: &str,
) -> Result<BusinessWorkspaceDto, LiveBrewError> {
    let branding = ensure_default_branding(&state.pool, owner_id, username).await?;
    let seat_rows = branding_seat_repo::list_seats_for_store(&state.pool, branding.store_id).await?;
    let aggs = table_order_repo::fetch_seat_aggregates_for_store(&state.pool, branding.store_id).await?;
    let seats = seat_rows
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
    let active_orders =
        table_order_repo::list_active_orders_for_store(&state.pool, branding.store_id).await?;
    Ok(BusinessWorkspaceDto {
        branding: row_to_branding_dto(&branding),
        seats,
        active_orders,
        server_epoch_ms: Utc::now().timestamp_millis(),
    })
}

pub async fn add_items_to_seat_order(
    state: &AppState,
    owner_id: Uuid,
    seat_id: Uuid,
    req: &AddTableOrderRequest,
) -> Result<TableLiveOrderDto, LiveBrewError> {
    let branding = branding_seat_repo::fetch_branding_by_owner(&state.pool, owner_id)
        .await?
        .ok_or_else(|| LiveBrewError::SeatNotFound(seat_id.to_string()))?;
    let seat = branding_seat_repo::fetch_seat_by_id(&state.pool, seat_id)
        .await?
        .ok_or_else(|| LiveBrewError::SeatNotFound(seat_id.to_string()))?;
    if seat.store_id != branding.store_id {
        return Err(LiveBrewError::UnauthorizedBarista);
    }

    let ord = table_order_repo::find_or_create_active_order(
        &state.pool,
        branding.store_id,
        seat.id,
        owner_id,
        req.customer_name.as_deref(),
        req.customer_notes.as_deref(),
    )
    .await?;

    for item in &req.items {
        table_order_repo::insert_order_item(&state.pool, ord.id, seat.id, item).await?;
    }

    broadcast_seat_aggregate(state, branding.store_id, seat.id).await;
    table_order_repo::fetch_active_order_for_seat(&state.pool, seat.id)
        .await?
        .ok_or_else(|| LiveBrewError::SeatNotFound(seat_id.to_string()))
}

pub async fn update_order_item(
    state: &AppState,
    owner_id: Uuid,
    item_id: Uuid,
    req: &UpdateOrderItemRequest,
) -> Result<TableOrderItemDto, LiveBrewError> {
    let branding = branding_seat_repo::fetch_branding_by_owner(&state.pool, owner_id)
        .await?
        .ok_or_else(|| LiveBrewError::SeatNotFound(item_id.to_string()))?;
    let (item, store_id, _, _) = table_order_repo::fetch_order_item_with_store(&state.pool, item_id)
        .await?
        .ok_or_else(|| LiveBrewError::SeatNotFound(item_id.to_string()))?;
    if store_id != branding.store_id {
        return Err(LiveBrewError::UnauthorizedBarista);
    }

    let updated = table_order_repo::update_item_status_and_eta(
        &state.pool,
        &item,
        req.status,
        req.estimated_minutes,
        req.delta_minutes,
    )
    .await?;
    broadcast_seat_aggregate(state, store_id, updated.seat_id).await;
    Ok(table_order_repo::row_to_item_dto(&updated))
}

pub async fn cancel_order_item(
    state: &AppState,
    owner_id: Uuid,
    item_id: Uuid,
) -> Result<bool, LiveBrewError> {
    let req = UpdateOrderItemRequest {
        status: Some(TableOrderItemStatus::Cancelled),
        estimated_minutes: None,
        delta_minutes: None,
    };
    let _ = update_order_item(state, owner_id, item_id, &req).await?;
    Ok(true)
}
