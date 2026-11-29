use uuid::Uuid;

use crate::{
    core::AppState,
    modules::live_brew::{
        error::LiveBrewError,
        mirror_dto::{
            BrandedSeatResolutionDto, CreateRealMirrorSessionRequest, LiveSessionMirrorSnapshot,
        },
        repositories::{branding_seat_repo, real_mirror_session_repo, table_order_repo},
        services::{
            mirror_state_machine::row_to_mirror_snapshot,
            seat_resolution_service,
            table_order_kds_service::ensure_default_branding,
        },
        table_order_dto::StartItemLiveBrewRequest,
    },
};

pub async fn start_live_brew_for_item(
    state: &AppState,
    owner_id: Uuid,
    username: &str,
    item_id: Uuid,
    req: &StartItemLiveBrewRequest,
) -> Result<LiveSessionMirrorSnapshot, LiveBrewError> {
    let branding = ensure_default_branding(&state.pool, owner_id, username).await?;
    let (item, store_id, order_number, customer_name) =
        table_order_repo::fetch_order_item_with_store(&state.pool, item_id)
            .await?
            .ok_or_else(|| LiveBrewError::SeatNotFound(item_id.to_string()))?;
    if store_id != branding.store_id {
        return Err(LiveBrewError::UnauthorizedBarista);
    }
    let seat = branding_seat_repo::fetch_seat_by_id(&state.pool, item.seat_id)
        .await?
        .ok_or_else(|| LiveBrewError::SeatNotFound(item.seat_id.to_string()))?;

    let session_req = CreateRealMirrorSessionRequest {
        seat_id: Some(seat.id),
        pos_order_id: Some(item.order_id),
        pos_order_number: Some(order_number),
        customer_name: Some(customer_name),
        selected_method_id: req.method_id.clone(),
        selected_method_name: req.method_name.clone(),
        selected_recipe_id: None,
        selected_recipe_title: req.recipe_title.clone().or_else(|| Some(item.item_name.clone())),
        recipe_snapshot_json: req.recipe_snapshot_json.clone(),
        selected_bean_id: None,
        bean_snapshot_json: req.bean_snapshot_json.clone(),
        initial_timer_running: Some(false),
        initial_elapsed_ms: Some(0),
        initial_step_index: Some(0),
        initial_temp_c: Some(92.0),
        initial_weight_g: Some(0.0),
    };

    let row = real_mirror_session_repo::create_real_session(
        &state.pool,
        owner_id,
        username,
        &session_req,
        state.config.jwt_secret_str(),
        true,
        Some(store_id),
    )
    .await?;

    table_order_repo::link_item_to_live_session(&state.pool, item.id, item.order_id, row.id).await?;
    let snap = row_to_mirror_snapshot(&row, Some((&branding.cafe_slug, &seat.seat_slug)), 0);
    state.live_brew_hub.mirror_hub.publish_snapshot(snap.clone());
    broadcast_seat_aggregate(state, store_id, seat.id).await;
    Ok(snap)
}

pub async fn clear_seat(
    state: &AppState,
    owner_id: Uuid,
    seat_id: Uuid,
) -> Result<BrandedSeatResolutionDto, LiveBrewError> {
    let branding = branding_seat_repo::fetch_branding_by_owner(&state.pool, owner_id)
        .await?
        .ok_or_else(|| LiveBrewError::SeatNotFound(seat_id.to_string()))?;
    let seat = branding_seat_repo::fetch_seat_by_id(&state.pool, seat_id)
        .await?
        .ok_or_else(|| LiveBrewError::SeatNotFound(seat_id.to_string()))?;
    if seat.store_id != branding.store_id {
        return Err(LiveBrewError::UnauthorizedBarista);
    }
    let archived_sids =
        table_order_repo::clear_seat_active_orders(&state.pool, branding.store_id, seat_id).await?;
    for sid in archived_sids {
        state.live_brew_hub.mirror_hub.remove_cached_session(sid);
    }
    let updated_seat = branding_seat_repo::fetch_seat_by_id(&state.pool, seat_id)
        .await?
        .unwrap_or(seat);
    let res = seat_resolution_service::build_seat_resolution(
        &state.pool,
        &state.live_brew_hub.mirror_hub,
        &branding,
        &updated_seat,
    )
    .await?;
    state.live_brew_hub.mirror_hub.publish_seat_update(seat_id, res.clone());
    Ok(res)
}

pub async fn broadcast_seat_aggregate(state: &AppState, store_id: Uuid, seat_id: Uuid) {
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
            state.live_brew_hub.mirror_hub.publish_seat_update(seat_id, res);
        }
    }
}
