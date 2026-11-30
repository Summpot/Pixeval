use pixeval_mako::MakoConfigurationDto;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct MobilePreferences {
    pub language: String,
    pub dark_theme: bool,
    pub image_cache_limit_mib: u32,
    pub cooldown_ms: u64,
    pub target_filter: String,
    pub illustration_rank_mode: String,
    pub novel_rank_mode: String,
    pub search_default_type: String,
    pub pinned_tags: Vec<String>,
    pub work_filter_expression: String,
    pub blocked_tags: Vec<String>,
    pub domain_fronting_enabled: bool,
    pub github_domain_fronting_enabled: bool,
    pub split_delay_ms: u64,
    pub proxy_url: Option<String>,
    pub mirror_host: Option<String>,
    pub host_ips: HashMap<String, Vec<String>>,
    pub github_host_ips: HashMap<String, Vec<String>>,
    pub download_path_macro: String,
    pub download_concurrency: u32,
    pub overwrite: bool,
    pub illustration_format: String,
    pub ugoira_format: String,
    pub novel_format: String,
    pub subscription_interval_seconds: u64,
    pub subscription_sync_on_foreground: bool,
    pub subscription_sync_in_background: bool,
    pub mcp_port: u16,
    pub mcp_write_tools: bool,
}
impl Default for MobilePreferences {
    fn default() -> Self {
        let config = MakoConfigurationDto::default();
        Self {
            language: String::new(),
            dark_theme: false,
            image_cache_limit_mib: 1024,
            cooldown_ms: config.cooldown_ms,
            target_filter: config.target_filter.unwrap_or_else(|| "for_android".into()),
            illustration_rank_mode: "day".into(),
            novel_rank_mode: "day".into(),
            search_default_type: "illust".into(),
            pinned_tags: Vec::new(),
            work_filter_expression: String::new(),
            blocked_tags: Vec::new(),
            domain_fronting_enabled: config.domain_fronting_enabled,
            github_domain_fronting_enabled: true,
            split_delay_ms: config.split_delay_ms,
            proxy_url: config.proxy_url,
            mirror_host: config.mirror_host,
            host_ips: config.host_ips,
            github_host_ips: HashMap::new(),
            download_path_macro: "@{id}@{is_pic_set?p@{pic_set_index}:}.@{ext}".into(),
            download_concurrency: 3,
            overwrite: false,
            illustration_format: "Original".into(),
            ugoira_format: "Original".into(),
            novel_format: "OriginalTxt".into(),
            subscription_interval_seconds: 1800,
            subscription_sync_on_foreground: false,
            subscription_sync_in_background: false,
            mcp_port: 17821,
            mcp_write_tools: false,
        }
    }
}
impl MobilePreferences {
    pub fn custom_proxy(address: &str) -> Result<String, String> {
        let address = address.trim();
        let invalid = || "代理地址须为 HTTP 主机和端口".to_owned();
        if address.is_empty() || address.bytes().any(|b| b.is_ascii_whitespace()) ||
            address.contains(['@', '?', '#', '\\']) { return Err(invalid()); }
        let raw = if address.contains("://") { address.to_owned() } else { format!("http://{address}") };
        let url = url::Url::parse(&raw).map_err(|_| invalid())?;
        if url.scheme() != "http" || url.host().is_none() || url.path() != "/" || url.port() == Some(0) {
            return Err(invalid());
        }
        Ok(url.origin().ascii_serialization())
    }

    pub fn image_mirror(&self) -> Result<Option<pixeval_maho::ImageMirror>, String> {
        pixeval_maho::ImageMirror::parse(self.mirror_host.as_deref())
    }

    /// Resolves the profile's transport choice for Pixiv and third-party clients.
    pub fn request_proxy(&self) -> Option<String> {
        self.proxy_url.clone().or_else(|| {
            pixeval_maho::system_proxy::has_system_proxy_selector()
                .then(|| pixeval_maho::system_proxy::SYSTEM_PROXY.to_owned())
        })
    }

    /// Release metadata uses a separate, unauthenticated client and the profile's proxy.
    pub fn github_network(&self) -> pixeval_update::UpdateNetworkOptions {
        pixeval_update::UpdateNetworkOptions {
            enable_domain_fronting: self.github_domain_fronting_enabled
                && self.proxy_url.as_deref().unwrap_or("").is_empty(),
            proxy_url: self.request_proxy().filter(|url| !url.is_empty()),
            custom_dns_mappings: self.github_host_ips.clone(),
        }
    }

    pub(super) fn configuration(&self) -> MakoConfigurationDto {
        MakoConfigurationDto {
            cooldown_ms: self.cooldown_ms,
            target_filter: Some(self.target_filter.clone()),
            domain_fronting_enabled: self.domain_fronting_enabled && self.proxy_url.as_deref().unwrap_or("").is_empty(),
            split_delay_ms: self.split_delay_ms,
            proxy_url: self.request_proxy(),
            // Mobile mirrors serve i.pximg.net assets. Authenticated API and
            // OAuth traffic retain the configured Pixiv endpoints.
            mirror_host: None,
            host_ips: self.host_ips.clone(),
            ..Default::default()
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        use pixeval_mako::{RankMode, SimpleWorkKind};
        if !(1..=4096).contains(&self.image_cache_limit_mib) {
            return Err("图片缓存容量须在 1 至 4096 MiB 之间".into());
        }
        if !matches!(
            self.search_default_type.as_str(),
            "illust" | "novel" | "user"
        ) {
            return Err("Unknown default search type".into());
        }
        for (kind, mode) in [
            (SimpleWorkKind::Illustration, &self.illustration_rank_mode),
            (SimpleWorkKind::Novel, &self.novel_rank_mode),
        ] {
            if !RankMode::supported_for(kind)
                .iter()
                .any(|rank| rank.as_str() == mode)
            {
                return Err("Unsupported default ranking mode for this work type".into());
            }
        }
        if self.cooldown_ms > 5000 {
            return Err("API request cooldown must be between 0 and 5000 ms".into());
        }
        if !matches!(self.target_filter.as_str(), "for_android" | "for_ios") {
            return Err("Unknown API target filter".into());
        }
        if self.download_concurrency == 0 || self.download_concurrency > 64 {
            return Err("Download concurrency must be between 1 and 64".into());
        }
        if !pixeval_download::analyze(&self.download_path_macro).is_success {
            return Err("Invalid download path macro".into());
        }
        if self.subscription_interval_seconds < 60 {
            return Err("Subscription interval must be at least 60 seconds".into());
        }
        if self.mcp_port == 0 {
            return Err("MCP requires a nonzero port".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proxy_accepts_http_authorities_and_never_returns_embedded_secrets() {
        for (address, expected) in [("127.0.0.1:8080", "http://127.0.0.1:8080"),
            ("HTTP://Proxy.Example:80/", "http://proxy.example"), ("[::1]:3128", "http://[::1]:3128")] {
            assert_eq!(MobilePreferences::custom_proxy(address).unwrap(), expected);
        }
        for invalid in ["", "https://proxy", "socks5://proxy", "user:secret@host:99", "http://a/b",
            "host/?token=secret", "host#secret", "a:0", "a:65536", "a\\b"] {
            assert!(MobilePreferences::custom_proxy(invalid).is_err());
        }
    }
    #[test]
    fn defaults_and_persisted_settings_are_valid() {
        let prefs = MobilePreferences::default();
        prefs.validate().unwrap();
        let serialized = serde_json::to_string(&prefs).unwrap();
        let restored: MobilePreferences = serde_json::from_str(&serialized).unwrap();
        assert_eq!(restored.download_path_macro, prefs.download_path_macro);
        assert!(!restored.mcp_write_tools);
    }
    #[test]
    fn missing_fields_use_current_defaults() {
        let prefs: MobilePreferences = serde_json::from_str(r#"{"language":"en-US"}"#).unwrap();
        assert_eq!(prefs.language, "en-US");
        assert_eq!(prefs.download_concurrency, 3);
        assert_eq!(prefs.image_cache_limit_mib, 1024);
        assert_eq!(prefs.illustration_rank_mode, "day");
        assert_eq!(prefs.novel_rank_mode, "day");
        assert_eq!(prefs.configuration().cooldown_ms, 700);
        assert_eq!(
            prefs.configuration().target_filter.as_deref(),
            Some("for_android")
        );
    }
}
