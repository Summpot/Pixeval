use nsh_core::prelude::*;
use pixeval_native::app::mobile::{MobilePreferences, has_system_proxy_selector};

#[cfg(target_os = "android")]
pub(super) fn resolve(origin: &str) -> std::io::Result<Option<String>> {
    use nsh::jni::objects::{JString, JValue};
    nsh::with_env(|env| {
        let class = crate::android_host::app_class(env, "io.github.pixeval.mobile.PixevalProxy")?;
        let uri = env.new_string(origin)?;
        let selected = env
            .call_static_method(
                class,
                "select",
                "(Ljava/lang/String;)Ljava/lang/String;",
                &[JValue::Object(&uri)],
            )?
            .l()?;
        if selected.is_null() {
            return Ok(None);
        }
        let value: String = env.get_string(&JString::from(selected))?.into();
        Ok(Some(value))
    })
    .map_err(|_| std::io::Error::other("Android system proxy unavailable"))?
    .ok_or_else(|| std::io::Error::other("Unsupported system proxy"))
    .map(|value| (!value.is_empty()).then_some(value))
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct ProxyOptions {
    pub profile: String,
    pub mode: String,
    pub address: String,
    pub system_available: bool,
}

/// The active profile's HTTP routing settings.
#[module]
pub struct ProxySettings;

#[module]
impl ProxySettings {
    /// Reads the configured mode. Unsupported legacy addresses stay private.
    pub async fn read() -> Result<ProxyOptions, String> {
        let owner = crate::accounts::epoch();
        crate::runtime().await?;
        crate::accounts::edit_profile(owner, move |rt| {
            let raw = rt.preferences().proxy_url;
            let system_available = has_system_proxy_selector();
            let mode = match raw.as_deref() {
                None if system_available => "system",
                None | Some("") => "direct",
                _ => "custom",
            };
            let address = raw
                .and_then(|value| MobilePreferences::custom_proxy(&value).ok())
                .unwrap_or_default();
            Ok(ProxyOptions {
                profile: owner.to_string(),
                mode: mode.into(),
                address,
                system_available,
            })
        })
        .await
    }

    /// Applies the choice to the API client, image cache and download queue together.
    pub async fn save(value: ProxyOptions) -> Result<(), String> {
        let owner = value.profile.parse().map_err(|_| "资料无效")?;
        let proxy = match value.mode.as_str() {
            "system" if has_system_proxy_selector() => None,
            "direct" => Some(String::new()),
            "custom" => Some(MobilePreferences::custom_proxy(&value.address)?),
            _ => return Err("此宿主不支持该代理模式".into()),
        };
        crate::accounts::edit_profile(owner, move |rt| {
            rt.edit_preferences(move |p| p.proxy_url = proxy)
        })
        .await
    }
}
