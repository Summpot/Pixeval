use crate::runtime;
use nsh_core::prelude::*;

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct RequestPreferences {
    pub profile: String,
    pub cooldown_ms: u32,
    pub target_filter: String,
    pub image_mirror: String,
}

/// Settings used by the active profile's Pixiv API client.
#[module]
pub struct RequestSettings;

#[module]
impl RequestSettings {
    /// Reads the interval between API requests and the target sent to Pixiv.
    pub async fn read() -> Result<RequestPreferences, String> {
        let owner = crate::accounts::epoch();
        runtime().await?;
        crate::accounts::edit_profile(owner, move |rt| {
            let preferences = rt.preferences();
            Ok(RequestPreferences {
                profile: owner.to_string(),
                cooldown_ms: preferences.cooldown_ms as u32,
                target_filter: preferences.target_filter,
                image_mirror: preferences.mirror_host.unwrap_or_default(),
            })
        })
        .await
    }

    /// Saves both fields together and updates the active client.
    pub async fn save(value: RequestPreferences) -> Result<(), String> {
        let owner = value.profile.parse().map_err(|_| "资料无效")?;
        crate::accounts::edit_profile(owner, move |session| {
            session.edit_preferences(move |prefs| {
                prefs.cooldown_ms = u64::from(value.cooldown_ms);
                prefs.target_filter = value.target_filter;
                let host = value.image_mirror.trim();
                prefs.mirror_host = (!host.is_empty()).then(|| host.to_owned());
            })
        })
        .await
    }
}
