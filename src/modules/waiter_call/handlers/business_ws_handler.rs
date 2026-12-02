use std::collections::HashMap;

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Query, State,
    },
    http::{header::AUTHORIZATION, HeaderMap},
    response::IntoResponse,
};
use chrono::Utc;
use uuid::Uuid;

use crate::{
    core::{error::AppError, jwt::JwtClaims, AppState},
    modules::waiter_call::{
        dto::WaiterCallItemDto,
        handlers::business_waiter_handler::resolve_business_store_id,
        protocol::{WaiterClientCommand, WaiterWsFrame},
        repositories::waiter_call_repo,
        services::waiter_dispatch_service,
    },
};

pub async fn waiter_business_ws(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let raw_token = headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .or_else(|| query.get("token").map(String::as_str))
        .ok_or_else(|| {
            AppError::Unauthorized("Token JWT diperlukan untuk Waiter WebSocket.".to_string())
        })?;

    let claims = state.jwt.verify_token(raw_token)?;
    let store_id = resolve_business_store_id(&state, &claims).await?;
    Ok(ws.on_upgrade(move |socket| handle_waiter_ws(socket, state, store_id, claims)))
}

async fn handle_waiter_ws(
    mut socket: WebSocket,
    state: AppState,
    store_id: Uuid,
    claims: JwtClaims,
) {
    let mut sub = state.waiter_bell_hub.subscribe_store(store_id);
    if let Ok(rows) = waiter_call_repo::list_active_calls_for_store(&state.pool, store_id).await {
        let sync = WaiterWsFrame::SnapshotSync {
            store_id,
            calls: rows.iter().map(WaiterCallItemDto::from_row).collect(),
            server_utc: Utc::now(),
        };
        if let Ok(json) = serde_json::to_string(&sync) {
            if socket.send(Message::Text(json.into())).await.is_err() {
                return;
            }
        }
    }

    let staff = if claims.username.trim().is_empty() {
        "Barista".to_string()
    } else {
        claims.username.clone()
    };

    loop {
        tokio::select! {
            inbound = socket.recv() => {
                let Some(Ok(msg)) = inbound else { break; };
                match msg {
                    Message::Text(txt) => {
                        if let Ok(cmd) = serde_json::from_str::<WaiterClientCommand>(&txt) {
                            match cmd {
                                WaiterClientCommand::Ping => {
                                    if let Ok(j) = serde_json::to_string(&WaiterWsFrame::Pong { server_utc: Utc::now() }) {
                                        if socket.send(Message::Text(j.into())).await.is_err() { break; }
                                    }
                                }
                                WaiterClientCommand::Ack {
                                    call_id,
                                    quick_reply_message,
                                    staff_name,
                                } => {
                                    let effective_staff = staff_name
                                        .as_deref()
                                        .map(str::trim)
                                        .filter(|s| !s.is_empty())
                                        .map(|s| s.chars().take(80).collect::<String>())
                                        .unwrap_or_else(|| staff.clone());
                                    let _ = waiter_dispatch_service::acknowledge_call(
                                        &state,
                                        store_id,
                                        call_id,
                                        claims.sub,
                                        effective_staff,
                                        quick_reply_message,
                                    )
                                    .await;
                                }
                                WaiterClientCommand::Resolve { call_id } => {
                                    let _ = waiter_dispatch_service::resolve_call(&state, store_id, call_id).await;
                                }
                            }
                        }
                    }
                    Message::Close(_) => break,
                    _ => {}
                }
            }
            ev = sub.recv() => {
                match ev {
                    Ok(frame) => {
                        if let Ok(json) = serde_json::to_string(frame.as_ref()) {
                            if socket.send(Message::Text(json.into())).await.is_err() { break; }
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    }
}
