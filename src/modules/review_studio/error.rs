use thiserror::Error;

use crate::core::error::AppError;

#[derive(Debug, Error)]
pub enum ReviewStudioError {
    #[error("URL Google Maps tidak valid: {0}")]
    InvalidGoogleMapsUrl(String),
    #[error("Host tidak diizinkan demi keamanan (hanya domain resmi Google Maps yang diterima): {0}")]
    SsrfHostBlocked(String),
    #[error("Place ID Google (`ChIJ...`) tidak ditemukan dari tautan tersebut.")]
    PlaceIdNotFound,
    #[error("Kartu/Stiker QR Google Review tidak ditemukan.")]
    CardNotFound,
    #[error("Fitur Google Review QR Studio hanya tersedia untuk akun Coffee Labs Business atau Admin.")]
    BusinessTierRequired,
    #[error("Gagal mengambil tautan Google Maps: {0}")]
    UpstreamFetchFailed(String),
    #[error("Kesalahan database Google Review Studio: {0}")]
    Database(#[from] sqlx::Error),
}

impl From<ReviewStudioError> for AppError {
    fn from(err: ReviewStudioError) -> Self {
        match err {
            ReviewStudioError::InvalidGoogleMapsUrl(_) | ReviewStudioError::PlaceIdNotFound => {
                AppError::BadRequest(err.to_string())
            }
            ReviewStudioError::SsrfHostBlocked(_) | ReviewStudioError::BusinessTierRequired => {
                AppError::Forbidden(err.to_string())
            }
            ReviewStudioError::CardNotFound => AppError::NotFound(err.to_string()),
            ReviewStudioError::UpstreamFetchFailed(_) => {
                AppError::ServiceUnavailable(err.to_string())
            }
            ReviewStudioError::Database(e) => AppError::Database(e),
        }
    }
}
