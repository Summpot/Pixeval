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
const FIELDS: &[(&str, &str)] = &[
    ("ApplicationSettings.CultureName", "language"),
    ("NetworkSettings.ApiRequestCooldown", "cooldown_ms"),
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
        if path == "SearchSettings.DefaultSimpleWorkType" {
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
    Ok(result)
}
fn revision(p: &MobilePreferences) -> Result<String, String> {
    Ok(layout_file::digest(&export(p)?.to_string()))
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
    for &(path, field) in FIELDS {
        let Some(source) = get(value, path) else {
            continue;
        };
        let val = match path {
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
    if applied.is_empty() {
        return Err("文件没有可导入的移动端设置".into());
    }
    let next: MobilePreferences =
        serde_json::from_value(output).map_err(|_| "设置值与字段类型不匹配")?;
    next.validate()?;
    Ok((next, applied))
}
fn skipped(value: &Value, prefix: &str, out: &mut Vec<String>) {
    if FIELDS.iter().any(|(k, _)| *k == prefix) {
        return;
    }
    if !prefix.is_empty()
        && !FIELDS
            .iter()
            .any(|(k, _)| k.starts_with(&format!("{prefix}.")))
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
            crate::subscriptions::refresh_schedule(rt);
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
