use axum::{extract::State, Json};
use serde_json::{json, Value};

use crate::{
    core::{error::ApiResponse, AppState},
    modules::business_radar::{
        dto::TrackRadarEventRequest,
        error::BusinessRadarError,
        services::radar_analytics_service,
    },
};

pub async fn track_event(
    State(state): State<AppState>,
    Json(req): Json<TrackRadarEventRequest>,
) -> Result<Json<ApiResponse<Value>>, BusinessRadarError> {
    radar_analytics_service::track_event(&state, req).await?;
    Ok(ApiResponse::ok("Analitik radar tercatat.", json!({ "recorded": true })))
}
