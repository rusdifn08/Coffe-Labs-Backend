use std::{convert::Infallible, sync::Arc, time::Duration};

use axum::{
    extract::{Path, State},
    response::sse::{Event, KeepAlive, Sse},
};
use futures_util::stream::Stream;
use tokio::sync::mpsc;

use crate::{
    core::{error::AppError, AppState},
    modules::live_brew::{
        handlers::viewer_resolve_handler::resolve_stream_target,
        mirror_protocol::MirrorDownstreamFrame,
    },
};

pub async fn viewer_v2_sse_stream(
    State(state): State<AppState>,
    Path(target): Path<String>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, AppError> {
    let resolved = resolve_stream_target(&state, &target).await?;
    let hub = Arc::clone(&state.live_brew_hub.mirror_hub);
    let (tx, rx) = mpsc::channel::<Arc<MirrorDownstreamFrame>>(64);

    tokio::spawn(async move {
        if resolved.seat.is_some() {
            let _ = tx.send(Arc::new(MirrorDownstreamFrame::SeatPosUpdate(resolved.clone()))).await;
        }
        if let Some(ref snap) = resolved.active_brew_session {
            let _ = tx.send(Arc::new(MirrorDownstreamFrame::MirrorSnapshot(snap.clone()))).await;
        }

        let mut session_rx = resolved.active_brew_session.as_ref().map(|s| hub.subscribe_session(s.session_id));
        let mut seat_rx = resolved.seat.as_ref().map(|seat| hub.subscribe_seat(seat.id));
        if session_rx.is_none() && seat_rx.is_none() {
            return;
        }

        loop {
            tokio::select! {
                ev = async {
                    match session_rx.as_mut() {
                        Some(sub) => sub.recv().await.ok(),
                        None => std::future::pending().await,
                    }
                } => {
                    let Some(frame) = ev else { break };
                    if tx.send(frame).await.is_err() { break; }
                }
                ev = async {
                    match seat_rx.as_mut() {
                        Some(sub) => sub.recv().await.ok(),
                        None => std::future::pending().await,
                    }
                } => {
                    let Some(frame) = ev else { break };
                    if tx.send(frame).await.is_err() { break; }
                }
            }
        }
    });

    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        let frame = rx.recv().await?;
        let item = match serde_json::to_string(frame.as_ref()) {
            Ok(j) => Event::default().data(j),
            Err(_) => Event::default().comment("skip"),
        };
        Some((Ok(item), rx))
    });
    Ok(Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)).text("ping")))
}
