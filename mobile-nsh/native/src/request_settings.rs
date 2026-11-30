use crate::runtime;
use nsh_core::prelude::*;

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct RequestPreferences {
    pub cooldown_ms: u32,
    pub target_filter: String,
}

/// Settings used by the active profile's Pixiv API client.
#[module]
pub struct RequestSettings;

#[module]
impl RequestSettings {
    /// Reads the interval between API requests and the target sent to Pixiv.
    pub async fn read() -> Result<RequestPreferences, String> {
        let preferences = runtime().await?.preferences();
        Ok(RequestPreferences {
            cooldown_ms: preferences.cooldown_ms as u32,
            target_filter: preferences.target_filter,
        })
    }

    /// Saves both fields together and updates the active client.
    pub async fn save(value: RequestPreferences) -> Result<(), String> {
        let session = runtime().await?;
        blocking(move || {
            session.edit_preferences(move |prefs| {
                prefs.cooldown_ms = u64::from(value.cooldown_ms);
                prefs.target_filter = value.target_filter;
            })
        })
        .await
        .map_err(|e| e.to_string())?
    }
}
