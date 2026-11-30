use axum::{http::StatusCode, response::{IntoResponse, Response}, Json};
use serde_json::json;
use thiserror::Error;

use crate::core::error::AppError;

#[derive(Debug, Error)]
pub enum WaiterCallError {
    #[error("Panggilan waiters tidak ditemukan.")]
    NotFound,
    #[error("Meja atau kafe yang dipindai tidak ditemukan / tidak aktif.")]
    SeatNotFound,
    #[error("Layanan panggil waiters untuk kafe ini sedang dinonaktifkan sementara.")]
    ServiceDisabled,
    #[error("Kafe sedang tutup di luar jam operasional ({open}–{close}).")]
    ClosedOperatingHours { open: String, close: String },
    #[error("Lokasi Anda terlalu jauh dari kafe (~{distance_m}m, maks {max_m}m). Pastikan Anda berada di area kafe.")]
    GeofenceOutOfRange { distance_m: i64, max_m: i32 },
    #[error("Izin lokasi GPS diperlukan untuk memverifikasi Anda berada di area kafe.")]
    GeofenceRequired,
    #[error("Mohon tunggu {retry_after_sec} detik sebelum memanggil waiters kembali.")]
    CooldownActive { retry_after_sec: i64 },
    #[error("Terlalu banyak permintaan dari perangkat Anda. Coba lagi sebentar lagi.")]
    RateLimited,
    #[error("Panggilan ini sudah direspons oleh {claimed_by}.")]
    AlreadyClaimed { claimed_by: String },
    #[error("Token sesi tamu tidak cocok atau sudah tidak berlaku.")]
    InvalidToken,
    #[error("Hanya akun Coffee Labs Business atau Admin yang dapat mengakses fitur ini.")]
    Forbidden,
    #[error("{0}")]
    BadRequest(String),
    #[error("Kesalahan internal waiter call: {0}")]
    Internal(String),
}

impl From<sqlx::Error> for WaiterCallError {
    fn from(err: sqlx::Error) -> Self {
        Self::Internal(err.to_string())
    }
}

impl From<WaiterCallError> for AppError {
    fn from(err: WaiterCallError) -> Self {
        match err {
            WaiterCallError::NotFound | WaiterCallError::SeatNotFound => {
                AppError::NotFound(err.to_string())
            }
            WaiterCallError::ServiceDisabled => AppError::ServiceUnavailable(err.to_string()),
            WaiterCallError::ClosedOperatingHours { .. } | WaiterCallError::Forbidden => {
                AppError::Forbidden(err.to_string())
            }
            WaiterCallError::GeofenceOutOfRange { .. }
            | WaiterCallError::GeofenceRequired
            | WaiterCallError::BadRequest(_)
            | WaiterCallError::InvalidToken => AppError::BadRequest(err.to_string()),
            WaiterCallError::CooldownActive { .. } | WaiterCallError::RateLimited => {
                AppError::RateLimited(err.to_string())
            }
            WaiterCallError::AlreadyClaimed { .. } => AppError::Conflict(err.to_string()),
            WaiterCallError::Internal(m) => AppError::Internal(m),
        }
    }
}

impl IntoResponse for WaiterCallError {
    fn into_response(self) -> Response {
        match &self {
            Self::CooldownActive { retry_after_sec } => (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({
                    "success": false,
                    "error_code": "COOLDOWN_ACTIVE",
                    "retry_after_sec": retry_after_sec,
                    "message": self.to_string(),
                })),
            )
                .into_response(),
            Self::AlreadyClaimed { claimed_by } => (
                StatusCode::CONFLICT,
                Json(json!({
                    "success": false,
                    "error_code": "ALREADY_CLAIMED",
                    "claimed_by": claimed_by,
                    "message": self.to_string(),
                })),
            )
                .into_response(),
            Self::GeofenceOutOfRange { distance_m, max_m } => (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "success": false,
                    "error_code": "GEOFENCE_OUT_OF_RANGE",
                    "distance_m": distance_m,
                    "max_m": max_m,
                    "message": self.to_string(),
                })),
            )
                .into_response(),
            _ => AppError::from(self).into_response(),
        }
    }
}
