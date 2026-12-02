use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

#[derive(Debug)]
pub enum VoiceRecipeError {
    AudioTooLarge,
    DailyQuotaExceeded { limit: i32, used: i32 },
    AllProvidersBusy(String),
    InvalidAudio(String),
    EmptyTranscript,
    Validation(String),
    Database(String),
}

impl From<sqlx::Error> for VoiceRecipeError {
    fn from(err: sqlx::Error) -> Self {
        Self::Database(err.to_string())
    }
}

impl VoiceRecipeError {
    pub fn error_code(&self) -> &'static str {
        match self {
            Self::AudioTooLarge => "AUDIO_TOO_LARGE",
            Self::DailyQuotaExceeded { .. } => "DAILY_QUOTA_EXCEEDED",
            Self::AllProvidersBusy(_) => "ALL_PROVIDERS_BUSY",
            Self::InvalidAudio(_) => "INVALID_AUDIO",
            Self::EmptyTranscript => "EMPTY_TRANSCRIPT",
            Self::Validation(_) => "VOICE_VALIDATION_ERROR",
            Self::Database(_) => "VOICE_DATABASE_ERROR",
        }
    }
}

impl IntoResponse for VoiceRecipeError {
    fn into_response(self) -> Response {
        let code = self.error_code();
        let (status, msg) = match self {
            Self::AudioTooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "Ukuran audio melebihi batas maksimum 1 MB (maksimal 60 detik AAC-LC).".to_string(),
            ),
            Self::DailyQuotaExceeded { limit, used } => (
                StatusCode::TOO_MANY_REQUESTS,
                format!(
                    "Kuota harian Voice-to-Recipe Anda sudah terpakai ({used}/{limit} hari ini). Gunakan input manual atau lanjut besok."
                ),
            ),
            Self::AllProvidersBusy(detail) => (
                StatusCode::SERVICE_UNAVAILABLE,
                format!("Mesin AI suara sedang padat: {detail}"),
            ),
            Self::InvalidAudio(m) => (StatusCode::BAD_REQUEST, m),
            Self::EmptyTranscript => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "Suara tidak terdengar jelas. Dekatkan mikrofon lalu ucapkan resep Anda.".to_string(),
            ),
            Self::Validation(m) => (StatusCode::UNPROCESSABLE_ENTITY, m),
            Self::Database(db_err) => {
                tracing::error!(error = %db_err, "VoiceRecipe DB error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Gagal menyimpan log atau resep Voice AI ke database.".to_string(),
                )
            }
        };
        (status, Json(json!({ "success": false, "code": code, "message": msg }))).into_response()
    }
}
