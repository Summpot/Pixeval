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
    pub error: Option<String>,
}

fn item_id(item: &DownloadItemSnapshot) -> String {
    // The full task key distinguishes two formats or destinations for one work.
    serde_json::to_string(&item.key).expect("download task keys serialize to JSON")
}

impl From<DownloadItemSnapshot> for QueueItem {
    fn from(item: DownloadItemSnapshot) -> Self {
        Self {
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

#[derive(Clone)]
struct AccountChanges(watch::Sender<()>);

impl Default for AccountChanges {
    fn default() -> Self {
        Self(watch::channel(()).0)
    }
}

pub(super) fn stop_observers() {
    global::<AccountChanges>()
        .get_untracked()
        .0
        .send_replace(());
    global::<Option<Subscription>>().set(None);
}

fn subscribe(manager: &Arc<DownloadManager>) -> watch::Receiver<()> {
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

fn apply(manager: &DownloadManager, item: DownloadItemSnapshot, command: &str) -> bool {
    match command {
        "pause" => manager.pause_work(item.key),
        "resume" => manager.resume_work(item.key),
        "cancel" => manager.cancel_work(item.key),
        "retry" => manager.retry_failed_work(item.key),
        "remove" => manager.remove_work(item.key, false),
        _ => false,
    }
}

#[module]
impl DownloadQueue {
    /// Delivers the current queue and subsequent changes while its page is open.
    pub fn observe(listener: Callback<Vec<QueueItem>>, cx: CallCx<'_>) -> Stop {
        let (stop, mut stopped) = oneshot::channel::<()>();
        cx.start(async move {
            let Some(session) = global::<Session>().get_untracked() else {
                return;
            };
            let manager = session.downloads();
            drop(session);
            let mut account = global::<AccountChanges>().get_untracked().0.subscribe();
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
        let manager = runtime().await?.downloads();
        blocking(move || {
            let item = manager
                .current_page_snapshot()
                .ordinary_items
                .into_iter()
                .find(|item| item_id(item) == id)
                .ok_or("下载记录已移除")?;
            let changed = apply(&manager, item, &command);
            changed.then_some(()).ok_or_else(|| "任务状态已改变".into())
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Rechecks selected ordinary tasks and returns how many accepted the command.
    pub async fn change_many(ids: Vec<String>, command: String) -> Result<u32, String> {
        let manager = runtime().await?.downloads();
        blocking(move || {
            let selected: HashSet<_> = ids.into_iter().collect();
            let mut changed = 0;
            for item in manager.current_page_snapshot().ordinary_items {
                if selected.contains(&item_id(&item)) && apply(&manager, item, &command) {
                    changed += 1;
                }
            }
            changed
        })
        .await
        .map_err(|e| e.to_string())
    }
}
