// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

use crate::models::{TokenResponse, TokenUser};
use parking_lot::RwLock;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const OAUTH_URL: &str = "https://oauth.secure.pixiv.net/auth/token";
pub const CLIENT_ID: &str = "MOBrBDS8blbauoSck0ZfDbtuzpyT";
pub const CLIENT_SECRET: &str = "lsACyCD94FhDUtGTXi3QzcFE2uU1hqtDaKeqrdwj";
pub const REDIRECT_URI: &str = "https://app-api.pixiv.net/web/v1/users/auth/pixiv/callback";

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("Network error during auth: {0}")]
    Network(#[from] pixeval_maho::MahoError),
    #[error("No refresh token available")]
    NoRefreshToken,
    #[error("Auth failed with status {0}: {1}")]
    AuthFailed(http::StatusCode, String),
    #[error("Deserialization error: {0}")]
    Json(#[from] serde_json::Error),
}

impl AuthError {
    pub(crate) fn invalidates_credentials(&self) -> bool {
        match self {
            Self::NoRefreshToken => true,
            Self::AuthFailed(status, _) => matches!(status.as_u16(), 400 | 401 | 403),
            Self::Network(_) | Self::Json(_) => false,
        }
    }
}

#[cfg(test)]
#[test]
fn only_permanent_auth_rejections_invalidate_saved_credentials() {
    for (status, invalid) in [(400, true), (401, true), (403, true), (408, false),
                             (429, false), (500, false), (503, false)] {
        let error = AuthError::AuthFailed(http::StatusCode::from_u16(status).unwrap(), String::new());
        assert_eq!(error.invalidates_credentials(), invalid, "{status}");
    }
}

#[derive(Clone, Debug)]
struct TokenEntry {
    response: TokenResponse,
    obtained_at: Instant,
}

#[derive(serde::Deserialize)]
struct TokenResponseEnvelope {
    response: Option<TokenResponse>,
    #[serde(flatten)]
    direct: Option<TokenResponse>,
}

pub(crate) fn parse_token_response(bytes: &[u8]) -> Result<TokenResponse, AuthError> {
    if let Ok(env) = serde_json::from_slice::<TokenResponseEnvelope>(bytes) {
        if let Some(resp) = env.response.or(env.direct) {
            return Ok(resp);
        }
    }
    let token_resp: TokenResponse = serde_json::from_slice(bytes)?;
    Ok(token_resp)
}

#[derive(Clone)]
pub struct OAuthManager {
    state: Arc<RwLock<Option<TokenEntry>>>,
    refresh_lock: Arc<tokio::sync::Mutex<()>>,
}

impl Default for OAuthManager {
    fn default() -> Self {
        Self::new()
    }
}

impl OAuthManager {
    pub fn new() -> Self {
        Self {
            state: Arc::new(RwLock::new(None)),
            refresh_lock: Arc::new(tokio::sync::Mutex::new(())),
        }
    }

    pub fn set_token_response(&self, resp: TokenResponse) {
        *self.state.write() = Some(TokenEntry {
            response: resp,
            obtained_at: Instant::now(),
        });
    }

    pub fn set_refresh_token(&self, refresh_token: String) {
        let mut guard = self.state.write();
        if guard.as_ref().is_some_and(|entry| entry.response.refresh_token == refresh_token) {
            return;
        }
        // Credentials for another account must not reuse a still-valid access
        // token or user from the previous account.
        {
            *guard = Some(TokenEntry {
                response: TokenResponse {
                    access_token: String::new(),
                    expires_in: 0,
                    token_type: "Bearer".to_string(),
                    refresh_token,
                    user: None,
                },
                obtained_at: Instant::now(),
            });
        }
    }

    pub fn set_user(&self, user: TokenUser) {
        let mut guard = self.state.write();
        if let Some(existing) = guard.as_mut() {
            existing.response.user = Some(user);
        } else {
            *guard = Some(TokenEntry {
                response: TokenResponse {
                    access_token: String::new(),
                    expires_in: 0,
                    token_type: "Bearer".to_string(),
                    refresh_token: String::new(),
                    user: Some(user),
                },
                obtained_at: Instant::now(),
            });
        }
    }

    pub fn clear(&self) {
        *self.state.write() = None;
    }

    pub fn invalidate_access_token(&self) {
        let mut guard = self.state.write();
        if let Some(existing) = guard.as_mut() {
            existing.response.access_token.clear();
        }
    }

    pub fn get_valid_access_token(&self) -> Option<String> {
        let guard = self.state.read();
        if let Some(entry) = guard.as_ref() {
            if entry.response.access_token.is_empty() {
                return None;
            }
            if entry.response.expires_in > 0 {
                // Buffer 300 seconds to refresh beforehand
                let valid_seconds = (entry.response.expires_in as u64).saturating_sub(300);
                if entry.obtained_at.elapsed() >= Duration::from_secs(valid_seconds) {
                    return None;
                }
            }
            return Some(entry.response.access_token.clone());
        }
        None
    }

    pub fn get_refresh_token(&self) -> Option<String> {
        let guard = self.state.read();
        guard
            .as_ref()
            .map(|t| t.response.refresh_token.clone())
            .filter(|t| !t.is_empty())
    }

    pub fn get_user(&self) -> Option<TokenUser> {
        let guard = self.state.read();
        guard.as_ref().and_then(|t| t.response.user.clone())
    }

    pub fn get_token_response(&self) -> Option<TokenResponse> {
        self.state.read().as_ref().map(|t| t.response.clone())
    }

    pub async fn refresh(
        &self,
        client: &pixeval_maho::MahoHttpClient,
    ) -> Result<TokenResponse, AuthError> {
        let _guard = self.refresh_lock.lock().await;
        // Double check after lock
        if self.get_valid_access_token().is_some() {
            if let Some(resp) = self.get_token_response() {
                return Ok(resp);
            }
        }

        let refresh_token = self.get_refresh_token().ok_or(AuthError::NoRefreshToken)?;

        let params = [
            ("client_id", CLIENT_ID),
            ("client_secret", CLIENT_SECRET),
            ("grant_type", "refresh_token"),
            ("refresh_token", &refresh_token),
            ("include_policy", "true"),
        ];

        let (client_time, client_hash) = crate::client::compute_client_hash();
        let resp = client
            .post(OAUTH_URL)
            .header("User-Agent", "PixivAndroidApp/6.199.0 (Android 15.0; Pixel 8)")
            .header("X-Client-Time", client_time)
            .header("X-Client-Hash", client_hash)
            .form(&params)
            .send()
            .await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text =
                String::from_utf8_lossy(&resp.bytes().await.unwrap_or_default()).into_owned();
            return Err(AuthError::AuthFailed(status, text));
        }

        let bytes = resp.bytes().await?;
        let token_resp = parse_token_response(&bytes)?;
        self.set_token_response(token_resp.clone());
        Ok(token_resp)
    }

    pub async fn exchange_code(
        &self,
        client: &pixeval_maho::MahoHttpClient,
        code: &str,
        code_verifier: &str,
    ) -> Result<TokenResponse, AuthError> {
        let params = [
            ("client_id", CLIENT_ID),
            ("client_secret", CLIENT_SECRET),
            ("grant_type", "authorization_code"),
            ("code", code),
            ("code_verifier", code_verifier),
            ("redirect_uri", REDIRECT_URI),
            ("include_policy", "true"),
        ];

        let (client_time, client_hash) = crate::client::compute_client_hash();
        let resp = client
            .post(OAUTH_URL)
            .header("User-Agent", "PixivAndroidApp/6.199.0 (Android 15.0; Pixel 8)")
            .header("X-Client-Time", client_time)
            .header("X-Client-Hash", client_hash)
            .form(&params)
            .send()
            .await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text =
                String::from_utf8_lossy(&resp.bytes().await.unwrap_or_default()).into_owned();
            return Err(AuthError::AuthFailed(status, text));
        }

        let bytes = resp.bytes().await?;
        let token_resp = parse_token_response(&bytes)?;
        self.set_token_response(token_resp.clone());
        Ok(token_resp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_refresh_credentials_invalidates_the_previous_account() {
        let oauth = OAuthManager::new();
        oauth.set_token_response(TokenResponse {
            access_token: "first-access".into(), refresh_token: "first-refresh".into(),
            expires_in: 3600, user: Some(crate::models::TokenUser { id: "1".into(), ..Default::default() }),
            ..Default::default()
        });
        oauth.set_refresh_token("first-refresh".into());
        assert!(oauth.get_valid_access_token().is_some());
        oauth.set_refresh_token("second-refresh".into());
        assert!(oauth.get_valid_access_token().is_none());
        assert!(oauth.get_user().is_none());
        assert_eq!(oauth.get_refresh_token().as_deref(), Some("second-refresh"));
    }

    #[test]
    fn test_parse_token_response_direct_and_wrapped() {
        let direct_json = r#"{
            "access_token": "direct_access_token",
            "expires_in": 3600,
            "token_type": "bearer",
            "refresh_token": "direct_refresh_token"
        }"#;
        let direct_parsed = parse_token_response(direct_json.as_bytes()).unwrap();
        assert_eq!(direct_parsed.access_token, "direct_access_token");
        assert_eq!(direct_parsed.refresh_token, "direct_refresh_token");

        let wrapped_json = r#"{
            "response": {
                "access_token": "wrapped_access_token",
                "expires_in": 3600,
                "token_type": "bearer",
                "refresh_token": "wrapped_refresh_token"
            }
        }"#;
        let wrapped_parsed = parse_token_response(wrapped_json.as_bytes()).unwrap();
        assert_eq!(wrapped_parsed.access_token, "wrapped_access_token");
        assert_eq!(wrapped_parsed.refresh_token, "wrapped_refresh_token");
    }
}
