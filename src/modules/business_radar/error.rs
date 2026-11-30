use axum::{http::StatusCode, response::{IntoResponse, Response}, Json};
use serde_json::json;

#[derive(Debug)]
pub enum BusinessRadarError {
    BusinessTierRequired,
    InvalidBoostRadius,
    PlacementRequired,
    PlaceAlreadyClaimed,
    BadRequest(String),
    NotFound,
    Database(sqlx::Error),
    Internal(String),
}

impl From<sqlx::Error> for BusinessRadarError {
    fn from(err: sqlx::Error) -> Self {
        Self::Database(err)
    }
}

impl IntoResponse for BusinessRadarError {
    fn into_response(self) -> Response {
        let (status, code, msg) = match self {
            Self::BusinessTierRequired => (
                StatusCode::FORBIDDEN,
                "BUSINESS_TIER_REQUIRED",
                "Fitur Pengaturan & Boost Prioritas Radar khusus untuk akun Coffee Labs Business.".to_string(),
            ),
            Self::InvalidBoostRadius => (
                StatusCode::BAD_REQUEST,
                "INVALID_BOOST_RADIUS",
                "Radius prioritas harus berada di antara 5 km sampai 10 km.".to_string(),
            ),
            Self::PlacementRequired => (
                StatusCode::BAD_REQUEST,
                "PLACEMENT_REQUIRED",
                "Aktifkan minimal satu penempatan: Cafe Radar atau Beans Radar.".to_string(),
            ),
            Self::PlaceAlreadyClaimed => (
                StatusCode::CONFLICT,
                "PLACE_ALREADY_CLAIMED",
                "Lokasi radar ini sudah diklaim oleh pemilik bisnis lain.".to_string(),
            ),
            Self::BadRequest(m) => (StatusCode::BAD_REQUEST, "BAD_REQUEST", m),
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                "NOT_FOUND",
                "Profil radar bisnis Anda belum terdaftar.".to_string(),
            ),
            Self::Database(err) => {
                tracing::error!(error = %err, "BusinessRadar DB error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "DB_ERROR",
                    "Terjadi kesalahan database saat memproses radar bisnis.".to_string(),
                )
            }
            Self::Internal(m) => (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR", m),
        };
        (
            status,
            Json(json!({ "success": false, "code": code, "message": msg })),
        )
            .into_response()
    }
}
