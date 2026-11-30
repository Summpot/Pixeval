use pixeval_mako::TokenResponse;
use pixeval_storage::StorageEngine;

/// One account's persistence target. A client keeps this binding for its lifetime.
pub trait MobileCredentials: Send + Sync {
    /// The UID bound to this live credential, including before the first refresh.
    fn account_id(&self) -> Option<i64> { None }
    fn store(&self, response: &TokenResponse) -> Result<(), String>;
    fn invalidate(&self) -> Result<(), String>;
}

// Compatibility for existing callers of MobileRuntime::open.
impl MobileCredentials for StorageEngine {
    fn store(&self, response: &TokenResponse) -> Result<(), String> {
        self.set_mobile_refresh_token(Some(response.refresh_token.clone()))
            .map_err(|e| e.to_string())
    }
    fn invalidate(&self) -> Result<(), String> {
        self.set_mobile_refresh_token(None)
            .map_err(|e| e.to_string())
    }
}
