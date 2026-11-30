use crate::{
    accounts::{edit_profile, epoch},
    queue::QueueItem,
};
use nsh_core::prelude::*;
use pixeval_native::app::mobile::MobileRuntime;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

static FOREGROUND: AtomicBool = AtomicBool::new(true);

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct Folder {
    pub row: String,
    pub target: String,
    pub title: String,
    pub source: u32,
    pub kind: u32,
    pub status: String,
    pub fetched: u32,
    pub total: u32,
    pub completed: u32,
    pub errors: u32,
    pub retained: bool,
    pub items: Vec<QueueItem>,
}
#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct FolderList {
    pub profile: String,
    pub signed_in: bool,
    pub enabled: bool,
    pub background_enabled: bool,
    pub interval: String,
    pub running: bool,
    pub pending_syncs: u32,
    pub last_synced: String,
    pub folders: Vec<Folder>,
}
fn number(id: &str) -> Result<i64, String> {
    id.trim()
        .parse::<i64>()
        .ok()
        .filter(|v| *v > 0)
        .ok_or_else(|| "请输入有效的正整数 ID".into())
}
fn revision(id: &str) -> Result<u64, String> {
    id.parse().map_err(|_| "资料无效".into())
}
fn options(source: u32, kind: u32) -> Result<(), String> {
    if source > 2 || kind > 2 || (source == 2 && kind == 0) {
        return Err("系列订阅须选择漫画或小说".into());
    }
    Ok(())
}
fn list(rt: &MobileRuntime, version: u64, open: Option<i64>) -> Result<FolderList, String> {
    let rows: HashMap<_, _> = rt
        .storage()
        .get_all_subscriptions()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|s| (s.history_entry_id, s))
        .collect();
    let engine = rt.subscriptions();
    let snapshot = rt.download_snapshot_with_subscriptions()?;
    let mut running = engine.is_sync_in_progress() || engine.get_pending_count() > 0;
    let folders = snapshot
        .folders
        .into_iter()
        .map(|f| {
            let row = rows.get(&f.subscription_id);
            let state = engine.get_fetch_state(f.subscription_id);
            running |= f.active_count > 0;
            Folder {
                row: f.subscription_id.to_string(),
                target: row.map(|v| v.id.to_string()).unwrap_or_default(),
                title: f.display_name,
                source: f.subscription_type,
                kind: f.work_kind,
                status: state
                    .as_ref()
                    .map(|s| format!("{:?}", s.status))
                    .unwrap_or_default(),
                fetched: state.map(|s| s.total_fetched).unwrap_or_default(),
                total: f.total_count,
                completed: f.completed_count,
                errors: f.error_count,
                retained: row.is_none(),
                items: if open == Some(f.subscription_id) {
                    f.items.into_iter().map(QueueItem::from).collect()
                } else {
                    Vec::new()
                },
            }
        })
        .collect();
    let prefs = rt.preferences();
    Ok(FolderList {
        profile: version.to_string(),
        signed_in: rt.subscription_owner_id().is_some(),
        enabled: prefs.subscription_sync_on_foreground,
        background_enabled: prefs.subscription_sync_in_background,
        interval: prefs.subscription_interval_seconds.to_string(),
        running,
        pending_syncs: engine.get_pending_count(),
        last_synced: rt.storage().latest_subscription_sync().map_err(|e| e.to_string())?
            .and_then(|secs| chrono::DateTime::from_timestamp(secs, 0))
            .map(|utc| utc.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M %:z").to_string())
            .unwrap_or_default(),
        folders,
    })
}
fn schedule(rt: &MobileRuntime, active: bool) {
    let prefs = rt.preferences();
    let engine = rt.subscriptions();
    if active && prefs.subscription_sync_on_foreground && rt.subscription_owner_id().is_some() {
        if !engine.is_daemon_running() {
            engine.start_daemon(prefs.subscription_interval_seconds);
        }
    } else if engine.is_daemon_running() {
        engine.stop_daemon();
    }
}

pub(super) fn refresh_schedule(rt: &MobileRuntime) -> Result<(), String> {
    schedule(rt, FOREGROUND.load(Ordering::Acquire));
    #[cfg(target_os = "android")]
    crate::accounts::scheduled::configure(rt)?;
    Ok(())
}

/// Manages scoped author, bookmark and series subscriptions and their retained downloads.
#[module]
pub struct MobileSubscriptions;
#[module]
impl MobileSubscriptions {
    /// Lists subscription progress and returns tasks for the expanded folder.
    pub async fn list(open: Option<String>) -> Result<FolderList, String> {
        let version = epoch();
        crate::runtime().await?;
        let open = open.as_deref().map(number).transpose()?;
        edit_profile(version, move |rt| list(rt, version, open)).await
    }
    /// Adds a source or atomically replaces one while retaining its existing queue.
    pub async fn save(
        profile: String,
        row: Option<String>,
        target: String,
        source: u32,
        kind: u32,
    ) -> Result<String, String> {
        options(source, kind)?;
        let target = number(&target)?;
        let row = row.as_deref().map(number).transpose()?;
        edit_profile(revision(&profile)?, move |rt| {
            let id = rt
                .storage()
                .save_subscription_source(row, target, source, kind)
                .map_err(|e| e.to_string())?;
            if let Some(old) = row.filter(|old| *old != id) {
                rt.subscriptions().remove_pending_subscription(old);
            }
            Ok(id.to_string())
        })
        .await
    }
    /// Removes a source and cancels outstanding fetches while keeping its queued and finished files.
    pub async fn remove(profile: String, row: String) -> Result<(), String> {
        let row = number(&row)?;
        edit_profile(revision(&profile)?, move |rt| {
            rt.subscriptions().remove_pending_subscription(row);
            rt.storage()
                .delete_subscription(row)
                .map_err(|e| e.to_string())?;
            Ok(())
        })
        .await
    }
    /// Enqueues one source or all sources, coalescing repeated requests.
    pub async fn sync(profile: String, row: Option<String>) -> Result<bool, String> {
        let row = row.as_deref().map(number).transpose()?;
        edit_profile(revision(&profile)?, move |rt| {
            if rt.subscription_owner_id().is_none() {
                return Err("请登录后同步此资料的订阅".into());
            }
            let _preparing = crate::download_service::prepare(rt, true)?;
            Ok(if let Some(row) = row {
                if rt
                    .storage()
                    .get_subscription_by_history_id(row)
                    .map_err(|e| e.to_string())?
                    .is_none()
                {
                    return Err("订阅已移除".into());
                }
                rt.subscriptions().queue_sync_subscription(row)
            } else {
                rt.subscriptions().queue_sync_all()
            })
        })
        .await
    }
    /// Applies an action to the exact tasks shown when the user chose the group.
    pub async fn change_folder(
        profile: String,
        row: String,
        ids: Vec<String>,
        command: String,
    ) -> Result<u32, String> {
        if !matches!(command.as_str(), "pause" | "resume" | "cancel" | "reset") {
            return Err("未知文件夹操作".into());
        }
        let row = number(&row)?;
        let wanted: std::collections::HashSet<_> = ids.into_iter().collect();
        edit_profile(revision(&profile)?, move |rt| {
            let folder = rt
                .download_snapshot_with_subscriptions()?
                .folders
                .into_iter()
                .find(|f| f.subscription_id == row)
                .ok_or("文件夹已移除")?;
            let manager = rt.downloads();
            let _preparing = crate::download_service::prepare(rt, !wanted.is_empty() && matches!(command.as_str(), "resume" | "reset"))?;
            let library = std::path::PathBuf::from(rt.directories().downloads);
            let mut count = 0;
            for item in folder
                .items
                .into_iter()
                .filter(|i| wanted.contains(&crate::queue::item_id(i)))
            {
                let changed = if command == "reset" {
                    manager.reset_work_in_library(item.key, &library)
                } else {
                    crate::queue::apply(&manager, item, &command)
                };
                if changed {
                    count += 1;
                }
            }
            Ok(count)
        })
        .await
    }
    /// Applies a queue command only to an item currently in the identified folder.
    pub async fn change_task(
        profile: String,
        row: String,
        key: String,
        command: String,
    ) -> Result<(), String> {
        let row = number(&row)?;
        edit_profile(revision(&profile)?, move |rt| {
            let item = rt
                .download_snapshot_with_subscriptions()?
                .folders
                .into_iter()
                .find(|f| f.subscription_id == row)
                .and_then(|f| {
                    f.items
                        .into_iter()
                        .find(|item| crate::queue::item_id(item) == key)
                })
                .ok_or("任务已移动或移除")?;
            let _preparing = crate::download_service::prepare(rt, matches!(command.as_str(), "resume" | "retry"))?;
            if crate::queue::apply(&rt.downloads(), item, &command) {
                Ok(())
            } else {
                Err("任务状态已变化，请刷新".into())
            }
        })
        .await
    }
    /// Save both independent opt-ins and apply them to the active profile.
    pub async fn configure(profile: String, enabled: bool, background: bool, interval: String) -> Result<(), String> {
        let interval = interval.parse::<u64>().map_err(|_| "同步间隔须填写秒数")?;
        edit_profile(revision(&profile)?, move |rt| {
            rt.edit_preferences(|p| {
                p.subscription_sync_on_foreground = enabled;
                p.subscription_sync_in_background = background;
                p.subscription_interval_seconds = interval;
            })?;
            refresh_schedule(rt)
        })
        .await
    }
    /// Starts eligible sync while the app is active and stops its timer in the background.
    pub async fn foreground(active: bool) -> Result<(), String> {
        FOREGROUND.store(active, Ordering::Release);
        let version = epoch();
        crate::runtime().await?;
        edit_profile(version, move |rt| {
            #[cfg(target_os = "android")]
            crate::accounts::scheduled::visible(active);
            schedule(rt, active);
            Ok(())
        })
        .await
    }
}
