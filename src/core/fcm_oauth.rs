use std::time::Duration;

use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};
use chrono::Utc;
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use serde::{Deserialize, Serialize};
use tracing::{error, warn};

use crate::core::{cache::AppCaches, error::AppError};

const FCM_OAUTH_CACHE_KEY: &str = "fcm_oauth_bearer";
const FCM_OAUTH_SCOPE: &str = "https://www.googleapis.com/auth/firebase.messaging";

#[derive(Debug, Clone, Deserialize)]
pub struct ServiceAccountCreds {
    pub project_id: String,
    pub client_email: String,
    pub private_key: String,
    #[serde(default = "default_token_uri")]
    pub token_uri: String,
}

fn default_token_uri() -> String {
    "https://oauth2.googleapis.com/token".to_string()
}

#[derive(Debug, Serialize)]
struct GoogleJwtClaims<'a> {
    iss: &'a str,
    scope: &'a str,
    aud: &'a str,
    iat: i64,
    exp: i64,
}

#[derive(Debug, Deserialize)]
struct GoogleTokenResp {
    access_token: String,
}

/// Google Service Account JWT Signer & OAuth2 Bearer Token Manager untuk FCM HTTP v1.
#[derive(Clone)]
pub struct FcmOAuthManager {
    creds: Option<ServiceAccountCreds>,
    http: reqwest::Client,
    project_id_override: Option<String>,
}

impl FcmOAuthManager {
    pub fn from_config(creds_path: Option<&str>, project_id: &str) -> Self {
        let http = reqwest::Client::builder()
            .pool_max_idle_per_host(16)
            .tcp_keepalive(Some(Duration::from_secs(60)))
            .timeout(Duration::from_secs(12))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        let creds = Self::load_credentials(creds_path);
        if creds.is_none() {
            warn!(
                "FCM v1 credentials belum dikonfigurasi (GOOGLE_APPLICATION_CREDENTIALS / FIREBASE_SERVICE_ACCOUNT_JSON); gateway berjalan pada mode dry-run lokal."
            );
        }

        let trimmed_pid = project_id.trim();
        let project_id_override = (!trimmed_pid.is_empty()).then(|| trimmed_pid.to_string());

        Self {
            creds,
            http,
            project_id_override,
        }
    }

    pub fn from_env() -> Self {
        let path = std::env::var("GOOGLE_APPLICATION_CREDENTIALS")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        let project_id = std::env::var("FCM_PROJECT_ID")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "coffe-labs".to_string());
        Self::from_config(path.as_deref(), &project_id)
    }

    fn parse_service_account_raw(raw: &str, source_name: &str) -> Option<ServiceAccountCreds> {
        let mut s = raw.trim();
        if (s.starts_with('\'') && s.ends_with('\'')) || (s.starts_with('"') && s.ends_with('"')) {
            if s.len() >= 2 && !s.starts_with("{\"") {
                s = s[1..s.len() - 1].trim();
            }
        }
        if s.is_empty() {
            return None;
        }

        let decoded_str: String = if !s.starts_with('{') {
            match BASE64_STANDARD.decode(s.as_bytes()) {
                Ok(bytes) => match String::from_utf8(bytes) {
                    Ok(txt) => txt,
                    Err(e) => {
                        error!(source = source_name, error = %e, "FIREBASE_SERVICE_ACCOUNT base64 bukan UTF-8 valid.");
                        return None;
                    }
                },
                Err(e) => {
                    error!(source = source_name, error = %e, "FIREBASE_SERVICE_ACCOUNT tidak diawali '{{' maupun base64 valid.");
                    return None;
                }
            }
        } else {
            s.to_string()
        };

        let parsed = match serde_json::from_str::<ServiceAccountCreds>(&decoded_str) {
            Ok(p) => Some(p),
            Err(_) => {
                // Fallback jika copy-paste Railway menyisipkan literal newline di dalam string JSON
                let normalized_newlines = decoded_str.replace("\r\n", "\\n").replace('\n', "\\n");
                match serde_json::from_str::<ServiceAccountCreds>(&normalized_newlines) {
                    Ok(p) => Some(p),
                    Err(e) => {
                        error!(source = source_name, error = %e, "Gagal parse JSON Service Account Firebase.");
                        None
                    }
                }
            }
        };

        parsed.map(|mut creds| {
            if creds.private_key.contains("\\n") {
                creds.private_key = creds.private_key.replace("\\n", "\n");
            }
            creds.project_id = creds.project_id.trim().to_string();
            creds.client_email = creds.client_email.trim().to_string();
            creds
        })
    }

    fn load_credentials(creds_path: Option<&str>) -> Option<ServiceAccountCreds> {
        for var_name in ["FIREBASE_SERVICE_ACCOUNT_JSON", "FIREBASE_SERVICE_ACCOUNT_BASE64"] {
            if let Ok(raw_json) = std::env::var(var_name) {
                if !raw_json.trim().is_empty() {
                    if let Some(parsed) = Self::parse_service_account_raw(&raw_json, var_name) {
                        return Some(parsed);
                    }
                }
            }
        }
        if let Some(path) = creds_path.map(str::trim).filter(|s| !s.is_empty()) {
            if let Ok(content) = std::fs::read_to_string(path) {
                if let Some(parsed) = Self::parse_service_account_raw(&content, path) {
                    return Some(parsed);
                }
            }
        }
        None
    }

    pub fn is_configured(&self) -> bool {
        self.creds.is_some()
    }

    pub fn creds(&self) -> Option<&ServiceAccountCreds> {
        self.creds.as_ref()
    }

    pub fn resolved_project_id(&self) -> &str {
        if let Some(pid) = &self.project_id_override {
            if pid != "coffe-labs" || self.creds.is_none() {
                return pid.as_str();
            }
        }
        self.creds
            .as_ref()
            .map(|c| c.project_id.as_str())
            .unwrap_or("coffe-labs")
    }

    pub async fn invalidate_cache(&self, caches: &AppCaches) {
        caches.fcm_token_l1.invalidate(FCM_OAUTH_CACHE_KEY).await;
    }

    /// Mengambil OAuth2 Bearer token dari L1 `moka` cache (55m TTL) atau menandatangani
    /// RS256 JWT assertion dan menukarkannya ke `https://oauth2.googleapis.com/token`.
    pub async fn get_valid_bearer_token(&self, caches: &AppCaches) -> Result<String, AppError> {
        if let Some(cached) = caches.fcm_token_l1.get(FCM_OAUTH_CACHE_KEY).await {
            return Ok(cached);
        }
        let creds = self.creds.as_ref().ok_or_else(|| {
            AppError::Unauthorized(
                "FCM service account credentials belum dikonfigurasi (GOOGLE_APPLICATION_CREDENTIALS)."
                    .to_string(),
            )
        })?;

        let token = self.exchange_jwt_for_token(creds).await?;
        caches
            .fcm_token_l1
            .insert(FCM_OAUTH_CACHE_KEY.to_string(), token.clone())
            .await;
        Ok(token)
    }

    async fn exchange_jwt_for_token(&self, creds: &ServiceAccountCreds) -> Result<String, AppError> {
        let now = Utc::now().timestamp();
        let claims = GoogleJwtClaims {
            iss: &creds.client_email,
            scope: FCM_OAUTH_SCOPE,
            aud: &creds.token_uri,
            iat: now,
            exp: now + 3_500,
        };
        let key = EncodingKey::from_rsa_pem(creds.private_key.as_bytes())
            .map_err(|e| AppError::Internal(format!("RSA private key FCM invalid: {e}")))?;
        let assertion = encode(&Header::new(Algorithm::RS256), &claims, &key)
            .map_err(|e| AppError::Internal(format!("Gagal sign JWT assertion FCM: {e}")))?;

        let resp = self
            .http
            .post(&creds.token_uri)
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
                ("assertion", assertion.as_str()),
            ])
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("OAuth2 FCM network error: {e}")))?;

        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            return Err(AppError::Internal(format!(
                "OAuth2 token exchange gagal (HTTP {status}): {body}"
            )));
        }

        let parsed: GoogleTokenResp = resp
            .json()
            .await
            .map_err(|e| AppError::Internal(format!("Parse respons OAuth2 FCM gagal: {e}")))?;
        Ok(parsed.access_token)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_service_account_handles_escaped_newlines_quotes_and_base64() {
        let raw_escaped = r#"{"project_id":"coffe-labs","client_email":"firebase@coffe-labs.iam.gserviceaccount.com","private_key":"-----BEGIN PRIVATE KEY-----\\nABC\\n-----END PRIVATE KEY-----\\n"}"#;
        let parsed = FcmOAuthManager::parse_service_account_raw(raw_escaped, "test_raw").expect("raw json");
        assert_eq!(parsed.project_id, "coffe-labs");
        assert!(parsed.private_key.contains('\n'));
        assert!(!parsed.private_key.contains("\\n"));

        let b64 = BASE64_STANDARD.encode(raw_escaped.as_bytes());
        let quoted_b64 = format!("'{b64}'");
        let from_b64 = FcmOAuthManager::parse_service_account_raw(&quoted_b64, "test_b64").expect("b64 json");
        assert_eq!(from_b64.client_email, "firebase@coffe-labs.iam.gserviceaccount.com");
    }
}
