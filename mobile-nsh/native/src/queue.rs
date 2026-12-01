use crate::{Session, runtime};
use nsh_core::prelude::*;
use pixeval_download::plan::{DownloadItemSnapshot, DownloadPageCallback, DownloadPageSnapshot};
use pixeval_download::{DownloadManager, DownloadState};
use std::collections::HashSet;
use std::sync::{Arc, Weak};
use tokio::sync::{oneshot, watch};

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct QueueItem {
    pub id: String,
    pub artwork_id: String,
    pub title: String,
    pub author: String,
    pub state: String,
    pub progress: u32,
    pub is_processing: bool,
    pub progress_known: bool,
    pub error: Option<String>,
    pub source: Option<crate::routes::LinkTarget>,
}

pub(super) fn item_id(item: &DownloadItemSnapshot) -> String {
    // The full task key distinguishes two formats or destinations for one work.
    serde_json::to_string(&item.key).expect("download task keys serialize to JSON")
}

impl From<DownloadItemSnapshot> for QueueItem {
    fn from(item: DownloadItemSnapshot) -> Self {
        // Restored records without children use 0/100 placeholders. A running
        // transfer with no Content-Length also reports zero until it finishes.
        let progress_known = !item.is_processing
            && (item.state == DownloadState::Completed
                || (item.progress_percentage > 0.0 && item.progress_percentage < 100.0));
        Self {
            source: pixeval_native::app::api::deeplink::mobile_destination(&item.website_uri)
                .or_else(|| pixeval_native::app::api::deeplink::mobile_destination(&item.app_uri))
                .map(Into::into),
            id: item_id(&item),
            artwork_id: item.artwork_id,
            title: item.title,
            author: item.author,
            state: match item.state {
                DownloadState::Queued => "queued",
                DownloadState::Running => "running",
                DownloadState::Paused => "paused",
                DownloadState::Cancelled => "cancelled",
                DownloadState::Error => "error",
                DownloadState::Pending => "pending",
                DownloadState::Completed => "completed",
            }
            .into(),
            progress: item.progress_percentage.round().clamp(0.0, 100.0) as u32,
            is_processing: item.is_processing,
            progress_known,
            error: item.error_message,
        }
    }
}

struct Changes(watch::Sender<()>);

impl DownloadPageCallback for Changes {
    fn on_page_snapshot(&self, _: DownloadPageSnapshot) {
        self.0.send_replace(());
    }
}

type Subscription = (Weak<DownloadManager>, watch::Receiver<()>);

pub(super) fn subscribe(manager: &Arc<DownloadManager>) -> watch::Receiver<()> {
    let shared = global::<Option<Subscription>>();
    let owner = Arc::downgrade(manager);
    if let Some((previous, receiver)) = shared.get_untracked()
        && previous.ptr_eq(&owner)
    {
        return receiver;
    }
    let (sender, receiver) = watch::channel(());
    manager.set_page_callback(Some(Box::new(Changes(sender))));
    shared.set(Some((owner, receiver.clone())));
    receiver
}

/// Observes and controls ordinary downloads in the current local profile.
#[module]
pub struct DownloadQueue;

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct OutputList {
    pub profile: String,
    pub files: Vec<String>,
}

pub(super) fn apply(manager: &DownloadManager, item: DownloadItemSnapshot, command: &str) -> bool {
    match command {
        "pause" => manager.pause_work(item.key),
        "resume" => manager.resume_work(item.key),
        "cancel" => manager.cancel_work(item.key),
        "retry" => manager.retry_failed_work(item.key),
        "remove" => manager.remove_work(item.key, false),
        _ => false,
    }
}

pub(super) fn completed_output(
    rt: &pixeval_native::app::mobile::MobileRuntime,
    id: &str,
    file: &str,
) -> Result<std::path::PathBuf, String> {
    let key = serde_json::from_str(id).map_err(|_| "无效的下载记录")?;
    let root = std::path::PathBuf::from(rt.directories().downloads)
        .canonicalize()
        .map_err(|_| "下载目录不可用")?;
    rt.downloads()
        .completed_output_files(&key, &root)?
        .into_iter()
        .find(|p| p.strip_prefix(&root).ok() == Some(std::path::Path::new(file)))
        .ok_or_else(|| "文件已移除或移动".to_string())
}

#[module]
impl DownloadQueue {
    /// Lists only the completed task's files in the active profile.
    pub async fn outputs(id: String) -> Result<OutputList, String> {
        let owner = crate::accounts::epoch();
        crate::accounts::edit_profile(owner, move |rt| {
            let key = serde_json::from_str(&id).map_err(|_| "无效的下载记录")?;
            let root = std::path::PathBuf::from(rt.directories().downloads)
                .canonicalize()
                .map_err(|_| "下载目录不可用")?;
            let files = rt
                .downloads()
                .completed_output_files(&key, &root)?
                .into_iter()
                .filter_map(|p| {
                    p.strip_prefix(&root)
                        .ok()
                        .map(|r| r.to_string_lossy().into_owned())
                })
                .collect();
            Ok(OutputList {
                profile: owner.to_string(),
                files,
            })
        })
        .await
    }
    /// Prepares the selected, still-existing output for the share sheet or save picker.
    pub async fn publish_output(
        profile: String,
        id: String,
        file: String,
    ) -> Result<String, String> {
        let owner = profile.parse::<u64>().map_err(|_| "资料无效")?;
        let shared = crate::accounts::share_root()?;
        crate::accounts::edit_profile(owner, move |rt| {
            let path = completed_output(rt, &id, &file)?;
            crate::shared_page::stage_file(&shared, &path)
        })
        .await
    }
    /// Deletes a single confirmed output while keeping this task's history.
    pub async fn delete_output(profile: String, id: String, file: String) -> Result<(), String> {
        let owner = profile.parse::<u64>().map_err(|_| "资料无效")?;
        crate::accounts::edit_profile(owner, move |rt| {
            let key = serde_json::from_str(&id).map_err(|_| "无效的下载记录")?;
            let root = std::path::PathBuf::from(rt.directories().downloads);
            if !std::path::Path::new(&file)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
            {
                return Err("无效的文件路径".into());
            }
            rt.downloads()
                .delete_completed_output(&key, &root, &root.join(file))
        })
        .await
    }
    /// Delivers the current queue and subsequent changes while its page is open.
    pub fn observe(listener: Callback<Vec<QueueItem>>, cx: CallCx<'_>) -> Stop {
        let (stop, mut stopped) = oneshot::channel::<()>();
        cx.start(async move {
            let Some(session) = global::<Session>().get_untracked() else {
                return;
            };
            let manager = session.downloads();
            drop(session);
            let mut account = crate::accounts::observe_epoch();
            let mut changes = subscribe(&manager);
            loop {
                changes.borrow_and_update();
                // Worker callbacks can arrive out of order. Read the manager
                // after each notification so a late progress tick cannot undo completion.
                let items = manager.current_page_snapshot().ordinary_items;
                listener.post(items.into_iter().map(QueueItem::from).collect());
                tokio::select! {
                    biased;
                    _ = account.changed() => break,
                    _ = &mut stopped => break,
                    change = changes.changed() => if change.is_err() { break; },
                }
            }
        });
        Stop::new(move || {
            let _ = stop.send(());
        })
    }

    /// Applies a command only while the task is in a compatible state.
    pub async fn change(id: String, command: String) -> Result<(), String> {
        let session = runtime().await?;
        blocking(move || {
            let manager = session.downloads();
            let item = manager
                .current_page_snapshot()
                .ordinary_items
                .into_iter()
                .find(|item| item_id(item) == id)
                .ok_or("下载记录已移除")?;
            let _preparing = crate::download_service::prepare(&session, matches!(command.as_str(), "resume" | "retry"))?;
            let changed = apply(&manager, item, &command);
            changed.then_some(()).ok_or_else(|| "任务状态已改变".into())
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Rechecks selected ordinary tasks and returns how many accepted the command.
    pub async fn change_many(ids: Vec<String>, command: String) -> Result<u32, String> {
        let session = runtime().await?;
        blocking(move || {
            let manager = session.downloads();
            let _preparing = crate::download_service::prepare(&session, !ids.is_empty() && matches!(command.as_str(), "resume" | "retry"))?;
            let selected: HashSet<_> = ids.into_iter().collect();
            let mut changed = 0;
            for item in manager.current_page_snapshot().ordinary_items {
                if selected.contains(&item_id(&item)) && apply(&manager, item, &command) {
                    changed += 1;
                }
            }
            Ok(changed)
        })
        .await
        .map_err(|e| e.to_string())?
    }
}
