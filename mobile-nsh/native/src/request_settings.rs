use crate::runtime;
use nsh_core::prelude::*;

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct RequestPreferences {
    pub profile: String,
    pub cooldown_ms: u32,
    pub target_filter: String,
    pub image_mirror: String,
    pub cookie_allowed: bool,
    pub cookie_saved: bool,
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
        let cookie_allowed = !crate::accounts::is_guest();
        crate::accounts::edit_profile(owner, move |rt| {
            let preferences = rt.preferences();
            Ok(RequestPreferences {
                profile: owner.to_string(),
                cooldown_ms: preferences.cooldown_ms as u32,
                target_filter: preferences.target_filter,
                image_mirror: preferences.mirror_host.unwrap_or_default(),
                cookie_allowed,
                cookie_saved: rt.client().has_profile_cookie(),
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

    /// Replaces or removes this account's protected Cookie header.
    pub async fn set_cookie(profile: String, value: Option<String>) -> Result<(), String> {
        let owner = profile.parse().map_err(|_| "资料无效")?;
        if let Some(cookie) = value.as_deref() {
            validate_cookie(cookie)?;
        }
        crate::accounts::set_cookie(owner, value).await
    }
}

fn validate_cookie(value: &str) -> Result<(), String> {
    let name_byte = |b: u8| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b);
    let cookie_octet =
        |b: u8| matches!(b, 0x21 | 0x23..=0x2b | 0x2d..=0x3a | 0x3c..=0x5b | 0x5d..=0x7e);
    if value.is_empty()
        || value.len() > 4096
        || !value.bytes().all(|b| (0x20..=0x7e).contains(&b))
        || !value.split(';').all(|pair| {
            pair.trim().split_once('=').is_some_and(|(key, val)| {
                let raw = val
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .unwrap_or(val);
                !key.is_empty() && key.bytes().all(name_byte) && raw.bytes().all(cookie_octet)
            })
        })
    {
        return Err("Cookie 须为有效的名称=值，可用分号分隔，总长度不超过 4096 字节".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_cookie_headers_without_echoing_their_contents() {
        for allowed in ["key=value", "fixture=a=b; second=2", "empty="] {
            assert!(validate_cookie(allowed).is_ok());
        }
        for invalid in [
            "",
            "fixture",
            "=value",
            "bad name=value",
            "a=1; broken",
            "a=1\r\nb=2",
        ] {
            assert!(validate_cookie(invalid).is_err());
        }
        assert!(validate_cookie(&format!("a={}", "x".repeat(4095))).is_err());
    }
}
