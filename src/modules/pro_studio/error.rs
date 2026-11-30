use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

#[derive(Debug)]
pub enum ProStudioError {
    ProTierRequired,
    ProhibitedTitleText(String),
    InvalidGrinderCalibration(String),
    BadRequest(String),
    Db(sqlx::Error),
    Internal(String),
}

impl From<sqlx::Error> for ProStudioError {
    fn from(e: sqlx::Error) -> Self {
        Self::Db(e)
    }
}

impl IntoResponse for ProStudioError {
    fn into_response(self) -> Response {
        let (status, code, message) = match self {
            Self::ProTierRequired => (
                StatusCode::FORBIDDEN,
                "PRO_TIER_REQUIRED",
                "Fitur ini memerlukan paket Coffee Labs Pro atau Business yang aktif.".to_string(),
            ),
            Self::ProhibitedTitleText(msg) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "PROHIBITED_TITLE_TEXT",
                msg,
            ),
            Self::InvalidGrinderCalibration(msg) => (
                StatusCode::BAD_REQUEST,
                "INVALID_GRINDER_CALIBRATION",
                msg,
            ),
            Self::BadRequest(msg) => (StatusCode::BAD_REQUEST, "BAD_REQUEST", msg),
            Self::Db(e) => {
                tracing::error!(error = %e, "Pro Studio database error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "DB_ERROR",
                    "Terjadi kendala saat mengakses data Pro Studio.".to_string(),
                )
            }
            Self::Internal(msg) => {
                tracing::error!(error = %msg, "Pro Studio internal error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "INTERNAL_ERROR",
                    "Terjadi kesalahan internal pada Pro Studio.".to_string(),
                )
            }
        };
        (status, Json(json!({ "success": false, "code": code, "message": message }))).into_response()
    }
}
