use axum::{http::StatusCode, response::{IntoResponse, Response}, Json};
use serde_json::json;
use thiserror::Error;

use crate::core::error::AppError;

#[derive(Debug, Error)]
pub enum SellerStoreError {
    #[error("Fitur Toko Marketplace Saya hanya tersedia untuk akun Coffee Labs Business atau Admin.")]
    BusinessTierRequired,
    #[error("Anda belum membuat Toko Marketplace. Silakan lengkapi profil toko terlebih dahulu.")]
    StoreNotFound,
    #[error("Akun Business ini sudah memiliki Toko Marketplace resmi.")]
    StoreAlreadyExists,
    #[error("Produk atau etalase tidak ditemukan di toko Anda.")]
    ItemNotFound,
    #[error("Ukuran foto melebihi batas kompresi optimal ({size_bytes} bytes > {max_bytes} bytes).")]
    ImageExceedsSizeBudget { size_bytes: i32, max_bytes: i32 },
    #[error("{0}")]
    BadRequest(String),
    #[error("Kesalahan internal seller store: {0}")]
    Internal(String),
}

impl From<sqlx::Error> for SellerStoreError {
    fn from(err: sqlx::Error) -> Self {
        Self::Internal(err.to_string())
    }
}

impl From<SellerStoreError> for AppError {
    fn from(err: SellerStoreError) -> Self {
        match err {
            SellerStoreError::BusinessTierRequired => AppError::Forbidden(err.to_string()),
            SellerStoreError::StoreNotFound | SellerStoreError::ItemNotFound => {
                AppError::NotFound(err.to_string())
            }
            SellerStoreError::StoreAlreadyExists => AppError::Conflict(err.to_string()),
            SellerStoreError::ImageExceedsSizeBudget { .. } | SellerStoreError::BadRequest(_) => {
                AppError::BadRequest(err.to_string())
            }
            SellerStoreError::Internal(m) => AppError::Internal(m),
        }
    }
}

impl IntoResponse for SellerStoreError {
    fn into_response(self) -> Response {
        match &self {
            Self::ImageExceedsSizeBudget { size_bytes, max_bytes } => (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "success": false,
                    "error_code": "IMAGE_EXCEEDS_SIZE_BUDGET",
                    "size_bytes": size_bytes,
                    "max_bytes": max_bytes,
                    "message": self.to_string(),
                })),
            )
                .into_response(),
            _ => AppError::from(self).into_response(),
        }
    }
}
