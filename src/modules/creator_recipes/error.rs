use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

#[derive(Debug)]
pub enum CreatorRecipeError {
    ProTierRequired,
    PhysicsValidation(String),
    BrewProofRequired,
    NotFound,
    Forbidden,
    Db(sqlx::Error),
}

impl From<sqlx::Error> for CreatorRecipeError {
    fn from(e: sqlx::Error) -> Self {
        Self::Db(e)
    }
}

impl IntoResponse for CreatorRecipeError {
    fn into_response(self) -> Response {
        let (status, code, message) = match self {
            Self::ProTierRequired => (
                StatusCode::FORBIDDEN,
                "PRO_TIER_REQUIRED",
                "Publikasi World Recipes memerlukan akun Coffee Labs Pro atau Business yang aktif.".to_string(),
            ),
            Self::PhysicsValidation(msg) => {
                (StatusCode::UNPROCESSABLE_ENTITY, "PHYSICS_VALIDATION", msg)
            }
            Self::BrewProofRequired => (
                StatusCode::FORBIDDEN,
                "BREW_PROOF_REQUIRED",
                "Anda harus menyelesaikan seduhan resep ini hingga timer selesai sebelum memberi rating.".to_string(),
            ),
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                "NOT_FOUND",
                "Resep kreator tidak ditemukan.".to_string(),
            ),
            Self::Forbidden => (
                StatusCode::FORBIDDEN,
                "FORBIDDEN",
                "Anda tidak memiliki akses untuk mengubah resep ini.".to_string(),
            ),
            Self::Db(e) => {
                tracing::error!(error = %e, "Creator Recipes DB error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "DB_ERROR",
                    "Terjadi kendala saat menyimpan resep kreator.".to_string(),
                )
            }
        };
        (status, Json(json!({ "success": false, "code": code, "message": message }))).into_response()
    }
}
