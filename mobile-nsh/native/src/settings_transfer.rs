use crate::{
    accounts::{edit_profile, epoch, share_root},
    download_settings::{self, DownloadOptions},
    layout_file,
};
use nsh_core::prelude::*;
use pixeval_native::app::mobile::{MobilePreferences, MobileRuntime};
use serde_json::{Value, json};
use std::path::Path;

// The left side is the desktop settings.yaml field. Only portable settings
// enter the preview or export. Credentials and directory grants live separately.
const PROXY_MODE: &str = "NetworkSettings.ProxySettings.ProxyType";
const PROXY_ADDRESS: &str = "NetworkSettings.ProxySettings.Proxy";
const FIELDS: &[(&str, &str)] = &[
    (PROXY_MODE, "proxy_url"),
    (PROXY_ADDRESS, "proxy_url"),
    ("NetworkSettings.PixivDomainFronting.EnablePixivDomainFronting", "domain_fronting_enabled"),
    ("NetworkSettings.GitHubDomainFronting.EnableGitHubDomainFronting", "github_domain_fronting_enabled"),
    ("ApplicationSettings.CultureName", "language"),
    ("NetworkSettings.ApiRequestCooldown", "cooldown_ms"),
    ("NetworkSettings.MirrorHost", "mirror_host"),
    ("BrowsingExperienceSettings.TargetFilter", "target_filter"),
    ("BrowsingExperienceSettings.PinnedTags", "pinned_tags"),
    ("BrowsingExperienceSettings.BlockedTags", "blocked_tags"),
    (
        "SearchSettings.RankOptions.IllustrationRankOption",
        "illustration_rank_mode",
    ),
    (
        "SearchSettings.RankOptions.NovelRankOption",
        "novel_rank_mode",
    ),
    (
        "SearchSettings.DefaultSimpleWorkType",
        "search_default_type",
    ),
    ("DownloadSettings.DownloadPathMacro", "download_path_macro"),
    ("DownloadSettings.OverwriteDownloadedFile", "overwrite"),
    (
        "DownloadSettings.MaxDownloadTaskConcurrencyLevel",
        "download_concurrency",
    ),
    (
        "DownloadSettings.DownloadFormats.IllustrationDownloadFormat",
        "illustration_format",
    ),
    (
        "DownloadSettings.DownloadFormats.UgoiraDownloadFormat",
        "ugoira_format",
    ),
    (
        "DownloadSettings.DownloadFormats.NovelDownloadFormat",
        "novel_format",
    ),
    (
        "DownloadSettings.EnableSubscriptionDaemon",
        "subscription_sync_on_foreground",
    ),
    (
        "DownloadSettings.SubscriptionDaemonIntervalMinutes",
        "subscription_interval_seconds",
    ),
    ("NativeShell.SearchDefaultType", "search_default_type"),
    ("NativeShell.BackgroundSubscriptionSync", "subscription_sync_in_background"),
    (
        "NativeShell.SubscriptionIntervalSeconds",
        "subscription_interval_seconds",
    ),
    ("NativeShell.WorkFilterExpression", "work_filter_expression"),
    ("NativeShell.DarkTheme", "dark_theme"),
    (
        "ApplicationSettings.FileCache.FileCacheSizeLimitInMegabytes",
        "image_cache_limit_mib",
    ),
];
fn get<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(value, |v, k| v.get(k))
}
fn put(root: &mut Value, path: &str, value: Value) {
    let mut dest = root;
    for key in path.split('.') {
        dest = &mut dest[key];
    }
    *dest = value;
}
fn export(p: &MobilePreferences) -> Result<Value, String> {
    let source = serde_json::to_value(p).map_err(|_| "无法读取设置")?;
    let mut result = json!({});
    for &(path, field) in FIELDS {
        let mut value = source[field].clone();
        if matches!(path, PROXY_MODE | PROXY_ADDRESS) {
            let (mode, address) = match p.proxy_url.as_deref() {
                None => ("System", String::new()),
                Some("") => ("None", String::new()),
                Some(raw) => match MobilePreferences::custom_proxy(raw) {
                    Ok(addr) => ("Custom", addr),
                    Err(_) => continue,
                },
            };
            value = if path == PROXY_MODE { json!(mode) } else { json!(address) };
        } else if path == "NetworkSettings.MirrorHost" {
            // Older profiles could store arbitrary text here. Export only a valid authority.
            if p.image_mirror().is_err() {
                continue;
            }
            value = json!(p.mirror_host.as_deref().unwrap_or("").trim());
        } else if path == "SearchSettings.DefaultSimpleWorkType" {
            if p.search_default_type == "user" {
                continue;
            }
            value = json!(if p.search_default_type == "novel" {
                "Novel"
            } else {
                "Illustration"
            });
        } else if path == "DownloadSettings.SubscriptionDaemonIntervalMinutes" {
            value = json!(p.subscription_interval_seconds / 60);
        }
        put(&mut result, path, value);
    }
    for resolver in crate::network_routes::RESOLVERS {
        if let Ok(ips) = crate::network_routes::parse_addresses(resolver.addresses(p).iter().map(String::as_str)) {
            put(&mut result, resolver.field, json!(ips));
        }
    }
    Ok(result)
}
fn revision(p: &MobilePreferences) -> Result<String, String> {
    Ok(layout_file::digest(&export(p)?.to_string()))
}

#[cfg(test)]
mod mirror_tests {
    use super::*;

    #[test]
    fn desktop_host_maps_round_trip_without_erasing_the_other_provider() {
        let mut source = json!({});
        let pixiv = "NetworkSettings.PixivDomainFronting.PixivImageNameResolver";
        let github = "NetworkSettings.GitHubDomainFronting.GitHubApiNameResolver";
        put(&mut source, pixiv, json!(["192.0.2.3"]));
        put(&mut source, github, json!(["::1"]));
        let (configured, names) = import(&source, &MobilePreferences::default()).unwrap();
        assert_eq!(names, [pixiv, github]);
        assert_eq!(configured.host_ips["i.pximg.net"], ["192.0.2.3"]);
        assert_eq!(configured.github_host_ips["api.github.com"], ["::1"]);
        let mut patch = json!({});
        put(&mut patch, github, json!([]));
        let restored = export(&import(&patch, &configured).unwrap().0).unwrap();
        assert_eq!(get(&restored, pixiv), Some(&json!(["192.0.2.3"])));
        assert_eq!(get(&restored, github), Some(&json!([])));
        put(&mut patch, github, json!(["example.invalid:80"]));
        assert!(import(&patch, &configured).is_err());
    }

    #[test]
    fn transfers_proxy_modes_and_rejects_sensitive_addresses_before_preview() {
        let previous = MobilePreferences::default();
        let mut patch = json!({});
        put(&mut patch, PROXY_MODE, json!("Custom"));
        assert!(import(&patch, &previous).is_err());
        put(&mut patch, PROXY_ADDRESS, json!("127.0.0.1:8080"));
        let (prefs, names) = import(&patch, &previous).unwrap();
        assert_eq!(names, [PROXY_MODE, PROXY_ADDRESS]);
        let saved = export(&prefs).unwrap();
        assert_eq!(get(&saved, PROXY_ADDRESS), Some(&json!("http://127.0.0.1:8080")));
        for (mode, expected) in [("None", Some("")), ("System", None)] {
            put(&mut patch, PROXY_MODE, json!(mode));
            assert_eq!(import(&patch, &prefs).unwrap().0.proxy_url.as_deref(), expected);
        }
        put(&mut patch, PROXY_ADDRESS, json!("http://user:fixture@localhost:80"));
        assert!(import(&patch, &prefs).is_err());
        let mut legacy = previous;
        legacy.proxy_url = Some("http://user:fixture@localhost:80".into());
        assert!(get(&export(&legacy).unwrap(), PROXY_ADDRESS).is_none());
    }

    #[test]
    fn transfers_only_valid_image_mirrors_and_supports_clearing() {
        let path = "NetworkSettings.MirrorHost";
        let prefs = MobilePreferences::default();
        let mut patch = json!({});
        put(&mut patch, path, json!("media.example:8443"));
        let (previous, _) = import(&patch, &prefs).unwrap();
        assert_eq!(
            get(&export(&previous).unwrap(), path),
            Some(&json!("media.example:8443"))
        );
        put(&mut patch, path, json!("someone@media.example"));
        assert!(import(&patch, &previous).is_err());
        let mut legacy = previous.clone();
        legacy.mirror_host = Some("someone@media.example".into());
        assert!(get(&export(&legacy).unwrap(), path).is_none());
        put(&mut patch, path, json!(""));
        let (cleared, _) = import(&patch, &previous).unwrap();
        assert!(cleared.mirror_host.is_none());
        assert_eq!(get(&export(&cleared).unwrap(), path), Some(&json!("")));
    }
}
fn import(
    value: &Value,
    previous: &MobilePreferences,
) -> Result<(MobilePreferences, Vec<String>), String> {
    if !value.is_object() {
        return Err("设置 YAML 须为分组键值表".into());
    }
    let mut output = serde_json::to_value(previous).map_err(|_| "无法读取设置")?;
    let mut applied = Vec::new();
    if get(value, PROXY_MODE).is_some() || get(value, PROXY_ADDRESS).is_some() {
        let mode = get(value, PROXY_MODE).map(|v| v.as_str().ok_or("代理模式无效")).transpose()?;
        let address = get(value, PROXY_ADDRESS).map(|v| v.as_str().ok_or("代理地址无效")).transpose()?;
        let parsed = address.filter(|s| !s.trim().is_empty()).map(MobilePreferences::custom_proxy).transpose()?;
        output["proxy_url"] = match mode {
            Some("System") => Value::Null,
            Some("None") => json!(""),
            Some("Custom") => {
                let addr = match address {
                    Some(_) => parsed,
                    None => previous.proxy_url.as_deref().and_then(|s| MobilePreferences::custom_proxy(s).ok()),
                };
                json!(addr.ok_or("自定义代理缺少地址")?)
            }
            None => json!(parsed.unwrap_or_default()),
            _ => return Err("代理模式无效".into()),
        };
    }
    for &(path, field) in FIELDS {
        let Some(source) = get(value, path) else {
            continue;
        };
        if matches!(path, PROXY_MODE | PROXY_ADDRESS) {
            applied.push(path.into());
            continue;
        }
        let val = match path {
            "NetworkSettings.MirrorHost" => {
                let host = source.as_str().ok_or("图片镜像主机格式无效")?.trim();
                json!((!host.is_empty()).then_some(host))
            }
            "SearchSettings.DefaultSimpleWorkType" => json!(match source.as_str() {
                Some("Illustration") => "illust",
                Some("Novel") => "novel",
                _ => return Err(format!("{path} 的作品类别无效")),
            }),
            "DownloadSettings.SubscriptionDaemonIntervalMinutes" => json!(
                source
                    .as_u64()
                    .and_then(|v| v.checked_mul(60))
                    .ok_or("订阅周期无效")?
            ),
            _ => source.clone(),
        };
        if source.is_null() {
            return Err(format!("{path} 不能为空"));
        }
        output[field] = val;
        applied.push(path.into());
    }
    let mut next: MobilePreferences =
        serde_json::from_value(output).map_err(|_| "设置值与字段类型不匹配")?;
    for resolver in crate::network_routes::RESOLVERS {
        if let Some(source) = get(value, resolver.field) {
            let entries: Vec<String> = serde_json::from_value(source.clone())
                .map_err(|_| "主机地址须为 IP 列表")?;
            let entries =
                crate::network_routes::parse_addresses(entries.iter().map(|ip| ip.trim()))?;
            resolver.set(&mut next, entries);
            applied.push(resolver.field.into());
        }
    }
    if applied.is_empty() {
        return Err("文件没有可导入的移动端设置".into());
    }
    if get(value, "NetworkSettings.MirrorHost").is_some() {
        next.image_mirror()?;
    }
    next.validate()?;
    Ok((next, applied))
}
fn skipped(value: &Value, prefix: &str, out: &mut Vec<String>) {
    let mut paths = FIELDS.iter().map(|(key, _)| *key)
        .chain(crate::network_routes::RESOLVERS.iter().map(|r| r.field));
    if paths.clone().any(|key| key == prefix) {
        return;
    }
    if !prefix.is_empty()
        && !paths.any(|key| key.starts_with(&format!("{prefix}.")))
    {
        out.push(prefix.into());
        return;
    }
    if let Some(group) = value.as_object() {
        for (key, value) in group {
            skipped(
                value,
                &if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                },
                out,
            );
        }
    } else if !prefix.is_empty() {
        out.push(prefix.into());
    }
}
fn validate_files(rt: &MobileRuntime, p: &MobilePreferences) -> Result<(), String> {
    let mp4 = rt.downloads().supports_mp4_export();
    let options = DownloadOptions {
        profile: String::new(),
        pattern: p.download_path_macro.clone(),
        concurrency: p.download_concurrency,
        overwrite: p.overwrite,
        manga: p.illustration_format.clone(),
        animation: p.ugoira_format.clone(),
        novel: p.novel_format.clone(),
        mp4_available: mp4,
    };
    download_settings::validate(&options, mp4)?;
    download_settings::previews(&options, Path::new(&rt.directories().downloads))?;
    Ok(())
}

fn validate_patch(
    rt: &MobileRuntime,
    previous: &MobilePreferences,
    next: &MobilePreferences,
) -> Result<(), String> {
    if previous.work_filter_expression != next.work_filter_expression {
        crate::discovery::validate_saved_expression(&next.work_filter_expression)?;
    }
    if previous.download_path_macro != next.download_path_macro
        || previous.illustration_format != next.illustration_format
        || previous.ugoira_format != next.ugoira_format
        || previous.novel_format != next.novel_format
    {
        validate_files(rt, next)?;
    }
    Ok(())
}
#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct Preview {
    pub profile: String,
    pub revision: String,
    pub patch: String,
    pub applied: Vec<String>,
    pub skipped: Vec<String>,
}
fn prepare(rt: &MobileRuntime, owner: u64, value: Value) -> Result<Preview, String> {
    let previous = rt.preferences();
    let (next, applied) = import(&value, &previous)?;
    validate_patch(rt, &previous, &next)?;
    let mut safe = json!({});
    for field in &applied {
        put(&mut safe, field, get(&value, field).unwrap().clone());
    }
    let mut ignored = Vec::new();
    skipped(&value, "", &mut ignored);
    Ok(Preview {
        profile: owner.to_string(),
        revision: revision(&previous)?,
        patch: safe.to_string(),
        applied,
        skipped: ignored,
    })
}
/// Transfers portable settings explicitly between profiles or devices.
#[module]
pub struct SettingsTransfer;
#[module]
impl SettingsTransfer {
    /// Opens a file and previews eligible fields; the profile is untouched.
    pub async fn pick() -> Result<Option<Preview>, String> {
        let owner = epoch();
        let Some(yaml) = layout_file::pick().await? else {
            return Ok(None);
        };
        let json = pixeval_config::yaml_to_json(yaml).map_err(|_| "无法解析 settings.yaml")?;
        let value = serde_json::from_str(&json).map_err(|_| "设置结构无效")?;
        edit_profile(owner, move |rt| prepare(rt, owner, value).map(Some)).await
    }
    /// Shows which settings will return to mobile defaults.
    pub async fn defaults() -> Result<Preview, String> {
        let owner = epoch();
        crate::runtime().await?;
        edit_profile(owner, move |rt| {
            prepare(rt, owner, export(&MobilePreferences::default())?)
        })
        .await
    }
    /// Applies the displayed fields only if the profile's settings are still current.
    pub async fn apply(preview: Preview) -> Result<(), String> {
        if preview.patch.len() as u64 > layout_file::LIMIT {
            return Err("设置文件过大".into());
        }
        let owner = preview.profile.parse::<u64>().map_err(|_| "资料无效")?;
        let value = serde_json::from_str(&preview.patch).map_err(|_| "设置预览无效")?;
        edit_profile(owner, move |rt| {
            rt.try_edit_preferences(|current| {
                if revision(current)? != preview.revision {
                    return Err("设置已更改，请重新预览".into());
                }
                let (next, _) = import(&value, current)?;
                validate_patch(rt, current, &next)?;
                *current = next;
                Ok(())
            })?;
            crate::subscriptions::refresh_schedule(rt)?;
            Ok(())
        })
        .await
    }
    /// Prepares settings.yaml for the system share or save dialog.
    pub async fn export_file() -> Result<String, String> {
        let root = share_root()?;
        let owner = epoch();
        crate::runtime().await?;
        edit_profile(owner, move |rt| {
            let yaml = pixeval_config::json_to_yaml(export(&rt.preferences())?.to_string())
                .map_err(|e| e.to_string())?;
            crate::shared_page::publish(
                &root,
                &layout_file::digest(&yaml),
                "settings.yaml",
                yaml.as_bytes(),
            )
        })
        .await
    }
}
