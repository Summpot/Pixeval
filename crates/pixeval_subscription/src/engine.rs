// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

use pixeval_download::DownloadManager;
use pixeval_mako::{MakoClient, WorkEntry};
use pixeval_storage::{StorageEngine, WorkSubscriptionRecord};

use crate::models::*;
use crate::queue::SubscriptionSyncQueue;

static SUBSCRIPTION_RUNTIME: LazyLock<tokio::runtime::Runtime> = LazyLock::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("pixeval-subscription-worker")
        .build()
        .expect("Failed to build Tokio runtime for subscription sync engine")
});

fn subscription_type_name(subscription_type: u32) -> String {
    match subscription_type {
        0 => "Bookmarks".to_string(),
        1 => "Posts".to_string(),
        _ => "Series".to_string(),
    }
}

struct EngineInner {
    queue: SubscriptionSyncQueue,
    active_request: Option<SyncRequestKind>,
    duplicate_counts: HashMap<i64, u32>,
    fetch_states: HashMap<i64, SubscriptionFetchState>,
    callback: Option<Arc<dyn SubscriptionProgressCallback>>,
    duplicate_stop_threshold: u32,
    storage: Option<Arc<StorageEngine>>,
    mako: Option<Arc<MakoClient>>,
    download: Option<Arc<DownloadManager>>,
    config: Option<SubscriptionSyncConfig>,
    is_running: bool,
    global_cancel: CancellationToken,
    active_sub_cancel: Option<CancellationToken>,
    active_subscription_id: Option<i64>,
    daemon_cancel: Option<CancellationToken>,
    daemon_interval_secs: u64,
    is_daemon_running: bool,
}

impl Drop for EngineInner {
    fn drop(&mut self) {
        if let Some(cb) = self.callback.take() {
            SUBSCRIPTION_RUNTIME.spawn(async move {
                drop(cb);
            });
        }
    }
}

#[derive(Clone, uniffi::Object)]
pub struct SubscriptionSync {
    inner: Arc<Mutex<EngineInner>>,
}

#[uniffi::export]
impl SubscriptionSync {
    #[uniffi::constructor]
    pub fn new(
        duplicate_stop_threshold: Option<u32>,
        callback: Option<Box<dyn SubscriptionProgressCallback>>,
    ) -> Self {
        Self {
            inner: Arc::new(Mutex::new(EngineInner {
                queue: SubscriptionSyncQueue::new(),
                active_request: None,
                duplicate_counts: HashMap::new(),
                fetch_states: HashMap::new(),
                callback: callback.map(Arc::from),
                duplicate_stop_threshold: duplicate_stop_threshold.unwrap_or(5),
                storage: None,
                mako: None,
                download: None,
                config: None,
                is_running: false,
                global_cancel: CancellationToken::new(),
                active_sub_cancel: None,
                active_subscription_id: None,
                daemon_cancel: None,
                daemon_interval_secs: 1800,
                is_daemon_running: false,
            })),
        }
    }

    #[uniffi::constructor]
    pub fn new_with_services(
        storage: Arc<StorageEngine>,
        mako: Arc<MakoClient>,
        download: Arc<DownloadManager>,
        config: SubscriptionSyncConfig,
        callback: Option<Box<dyn SubscriptionProgressCallback>>,
    ) -> Self {
        let threshold = config.duplicate_stop_threshold;
        Self {
            inner: Arc::new(Mutex::new(EngineInner {
                queue: SubscriptionSyncQueue::new(),
                active_request: None,
                duplicate_counts: HashMap::new(),
                fetch_states: HashMap::new(),
                callback: callback.map(Arc::from),
                duplicate_stop_threshold: threshold,
                storage: Some(storage),
                mako: Some(mako),
                download: Some(download),
                config: Some(config),
                is_running: false,
                global_cancel: CancellationToken::new(),
                active_sub_cancel: None,
                active_subscription_id: None,
                daemon_cancel: None,
                daemon_interval_secs: 1800,
                is_daemon_running: false,
            })),
        }
    }

    pub fn update_config(&self, config: SubscriptionSyncConfig) {
        let mut inner = self.inner.lock();
        inner.duplicate_stop_threshold = config.duplicate_stop_threshold;
        inner.config = Some(config);
    }

    pub fn queue_sync_all(&self) -> bool {
        let mut inner = self.inner.lock();
        let active = inner.active_request.clone();
        let enqueued = inner.queue.try_enqueue(SyncRequestKind::All, active.as_ref());
        if enqueued {
            drop(inner);
            Self::maybe_start_worker(&self.inner);
            true
        } else {
            false
        }
    }

    pub fn queue_sync_subscription(&self, subscription_id: i64) -> bool {
        let mut inner = self.inner.lock();
        let active = inner.active_request.clone();
        let enqueued = inner.queue.try_enqueue(
            SyncRequestKind::Single { subscription_id },
            active.as_ref(),
        );
        if enqueued {
            drop(inner);
            Self::maybe_start_worker(&self.inner);
            true
        } else {
            false
        }
    }

    pub fn remove_pending_subscription(&self, subscription_id: i64) {
        let mut inner = self.inner.lock();
        inner.queue.remove_subscription(subscription_id);
        if inner.active_subscription_id == Some(subscription_id) {
            if let Some(ref token) = inner.active_sub_cancel {
                token.cancel();
            }
        }
    }

    pub fn cancel_active(&self) {
        let inner = self.inner.lock();
        if let Some(ref token) = inner.active_sub_cancel {
            token.cancel();
        }
    }

    pub fn cancel_all(&self) {
        let mut inner = self.inner.lock();
        inner.global_cancel.cancel();
        if let Some(ref token) = inner.active_sub_cancel {
            token.cancel();
        }
        inner.queue.clear();
        inner.active_request = None;
    }

    pub fn is_sync_in_progress(&self) -> bool {
        let inner = self.inner.lock();
        inner.is_running
    }

    pub fn try_dequeue_sync_request(&self) -> Option<SyncRequestKind> {
        let mut inner = self.inner.lock();
        if let Some(req) = inner.queue.try_dequeue() {
            inner.active_request = Some(req.clone());
            Some(req)
        } else {
            None
        }
    }

    pub fn complete_active_sync_request(&self, _request: SyncRequestKind) {
        let mut inner = self.inner.lock();
        inner.active_request = None;
    }

    pub fn record_work_processed(&self, subscription_id: i64, is_duplicate: bool) -> bool {
        let mut inner = self.inner.lock();
        let stopped = Self::record_work_processed_internal(&mut inner, subscription_id, is_duplicate);
        let count = inner.duplicate_counts.get(&subscription_id).copied().unwrap_or(0);
        let callback = inner.callback.clone();
        drop(inner);
        if stopped { if let Some(cb) = callback { cb.on_duplicate_stopped(subscription_id, count); } }
        stopped
    }

    pub fn reset_duplicate_counter(&self, subscription_id: i64) {
        let mut inner = self.inner.lock();
        inner.duplicate_counts.remove(&subscription_id);
    }

    pub fn set_fetch_state(
        &self,
        subscription_id: i64,
        page: u32,
        total_fetched: u32,
        fetch_status: SubscriptionStatus,
    ) {
        let mut inner = self.inner.lock();
        let state = SubscriptionFetchState {
            subscription_id,
            page,
            total_fetched,
            status: fetch_status,
        };
        inner.fetch_states.insert(subscription_id, state.clone());
        let callback = inner.callback.clone();
        drop(inner);
        if let Some(cb) = callback {
            cb.on_fetch_state_changed(state);
        }
    }

    pub fn get_fetch_state(&self, subscription_id: i64) -> Option<SubscriptionFetchState> {
        let inner = self.inner.lock();
        inner.fetch_states.get(&subscription_id).cloned()
    }

    pub fn notify_item_fetched(&self, item: SubscriptionDownloadItem) {
        let callback = self.inner.lock().callback.clone();
        if let Some(cb) = callback { cb.on_item_fetched(item); }
    }

    pub fn get_pending_count(&self) -> u32 {
        let inner = self.inner.lock();
        inner.queue.count() as u32
    }

    pub fn clear_queue(&self) {
        let mut inner = self.inner.lock();
        inner.queue.clear();
    }

    pub fn start_daemon(&self, interval_secs: u64) {
        let mut inner = self.inner.lock();
        if let Some(ref cancel) = inner.daemon_cancel {
            cancel.cancel();
        }
        let cancel = CancellationToken::new();
        inner.daemon_cancel = Some(cancel.clone());
        inner.daemon_interval_secs = interval_secs.max(1);
        inner.is_daemon_running = true;
        let callback = inner.callback.clone();
        drop(inner);
        if let Some(cb) = callback { cb.on_daemon_state_changed(true); }

        let clone = self.clone();
        SUBSCRIPTION_RUNTIME.spawn(async move {
            clone.queue_sync_all();

            loop {
                let interval = {
                    let inner = clone.inner.lock();
                    if !inner.is_daemon_running {
                        break;
                    }
                    inner.daemon_interval_secs
                };

                tokio::select! {
                    _ = cancel.cancelled() => {
                        break;
                    }
                    _ = tokio::time::sleep(tokio::time::Duration::from_secs(interval)) => {
                        let should_run = {
                            let inner = clone.inner.lock();
                            inner.is_daemon_running && !cancel.is_cancelled()
                        };
                        if should_run {
                            clone.queue_sync_all();
                        }
                    }
                }
            }

            let mut inner = clone.inner.lock();
            if inner.is_daemon_running {
                inner.is_daemon_running = false;
                let callback = inner.callback.clone();
                drop(inner);
                if let Some(cb) = callback { cb.on_daemon_state_changed(false); }
            }
        });
    }

    pub fn stop_daemon(&self) {
        let mut inner = self.inner.lock();
        if let Some(ref cancel) = inner.daemon_cancel {
            cancel.cancel();
        }
        inner.daemon_cancel = None;
        if inner.is_daemon_running {
            inner.is_daemon_running = false;
            let callback = inner.callback.clone();
            drop(inner);
            if let Some(cb) = callback { cb.on_daemon_state_changed(false); }
        }
    }

    pub fn is_daemon_running(&self) -> bool {
        let inner = self.inner.lock();
        inner.is_daemon_running
    }

    pub fn set_daemon_interval(&self, interval_secs: u64) {
        let mut inner = self.inner.lock();
        inner.daemon_interval_secs = interval_secs.max(1);
    }

    pub fn get_daemon_interval(&self) -> u64 {
        let inner = self.inner.lock();
        inner.daemon_interval_secs
    }
}

impl SubscriptionSync {
    /// Check the sources belonging to the just-finished scheduled run.
    pub fn has_failed_sources(&self, ids: &[i64]) -> bool {
        let inner = self.inner.lock();
        ids.iter().any(|id| inner.fetch_states.get(id)
            .is_some_and(|state| state.status == SubscriptionStatus::Failed))
    }

    fn commit_metadata(
        storage: &StorageEngine, sub: &WorkSubscriptionRecord, name: String, account: String,
        avatar: String, callback: Option<&dyn SubscriptionProgressCallback>,
    ) -> Result<WorkSubscriptionRecord, pixeval_storage::StorageError> {
        let record = storage.refresh_subscription_details(sub, &name, &account, &avatar)?;
        if let Some(cb) = callback { cb.on_subscription_updated(record.clone()); }
        Ok(record)
    }

    fn record_work_processed_internal(
        inner: &mut EngineInner,
        subscription_id: i64,
        is_duplicate: bool,
    ) -> bool {
        let threshold = inner.duplicate_stop_threshold;
        let count = inner.duplicate_counts.entry(subscription_id).or_insert(0);

        if is_duplicate {
            *count += 1;
            if *count >= threshold {
                return true;
            }
            false
        } else {
            *count = 0;
            false
        }
    }

    fn maybe_start_worker(inner_arc: &Arc<Mutex<EngineInner>>) {
        let mut inner = inner_arc.lock();
        if inner.storage.is_none() || inner.mako.is_none() || inner.download.is_none() {
            return;
        }

        if !inner.is_running {
            inner.is_running = true;
            inner.global_cancel = CancellationToken::new();
            let clone = inner_arc.clone();
            SUBSCRIPTION_RUNTIME.spawn(async move {
                Self::run_worker(clone).await;
            });
        }
    }

    async fn run_worker(inner_arc: Arc<Mutex<EngineInner>>) {
        loop {
            let (req, sub_cancel, storage, mako, download, config, callback) = {
                let mut inner = inner_arc.lock();
                if inner.global_cancel.is_cancelled() {
                    inner.is_running = false;
                    inner.active_request = None;
                    inner.active_sub_cancel = None;
                    let callback = inner.callback.clone();
                    drop(inner);
                    if let Some(cb) = callback { cb.on_sync_finished(); }
                    break;
                }
                match inner.queue.try_dequeue() {
                    Some(req) => {
                        inner.active_request = Some(req.clone());
                        let token = CancellationToken::new();
                        inner.active_sub_cancel = Some(token.clone());
                        let storage = inner.storage.clone();
                        let mako = inner.mako.clone();
                        let download = inner.download.clone();
                        let config = inner.config.clone();
                        let callback = inner.callback.clone();
                        (req, token, storage, mako, download, config, callback)
                    }
                    None => {
                        inner.is_running = false;
                        inner.active_request = None;
                        inner.active_sub_cancel = None;
                        let callback = inner.callback.clone();
                        drop(inner);
                        if let Some(cb) = callback { cb.on_sync_finished(); }
                        break;
                    }
                }
            };

            if let (Some(storage), Some(mako), Some(download), Some(config)) =
                (storage, mako, download, config)
            {
                match req {
                    SyncRequestKind::All => {
                        Self::process_sync_all(
                            &inner_arc,
                            storage,
                            mako,
                            download,
                            config,
                            callback,
                            sub_cancel,
                        )
                        .await;
                    }
                    SyncRequestKind::Single { subscription_id } => {
                        Self::process_sync_single(
                            &inner_arc,
                            subscription_id,
                            storage,
                            mako,
                            download,
                            config,
                            callback,
                            sub_cancel,
                        )
                        .await;
                    }
                }
            }

            {
                let mut inner = inner_arc.lock();
                inner.active_request = None;
                inner.active_sub_cancel = None;
                inner.active_subscription_id = None;
            }
        }
    }

    async fn process_sync_all(
        inner: &Arc<Mutex<EngineInner>>,
        storage: Arc<StorageEngine>,
        mako: Arc<MakoClient>,
        download: Arc<DownloadManager>,
        config: SubscriptionSyncConfig,
        callback: Option<Arc<dyn SubscriptionProgressCallback>>,
        cancel_token: CancellationToken,
    ) {
        let subscriptions = match storage.get_all_subscriptions() {
            Ok(subs) => subs,
            Err(_) => return,
        };

        let mut total_new_works = 0u32;
        for sub in subscriptions {
            if cancel_token.is_cancelled() {
                break;
            }
            let sub_cancel = {
                let mut g = inner.lock();
                if g.global_cancel.is_cancelled() {
                    break;
                }
                let token = cancel_token.child_token();
                g.active_sub_cancel = Some(token.clone());
                token
            };
            let count = Self::sync_subscription_internal(
                inner,
                sub,
                storage.clone(),
                mako.clone(),
                download.clone(),
                &config,
                callback.as_deref(),
                sub_cancel,
            )
            .await;
            total_new_works += count;
        }

        if total_new_works > 0 {
            if let Some(ref cb) = callback {
                cb.on_new_works_ingested(total_new_works);
            }
        }
    }

    async fn process_sync_single(
        inner: &Arc<Mutex<EngineInner>>,
        subscription_id: i64,
        storage: Arc<StorageEngine>,
        mako: Arc<MakoClient>,
        download: Arc<DownloadManager>,
        config: SubscriptionSyncConfig,
        callback: Option<Arc<dyn SubscriptionProgressCallback>>,
        cancel_token: CancellationToken,
    ) {
        let sub = match storage.get_subscription_by_history_id(subscription_id) {
            Ok(Some(s)) => s,
            _ => return,
        };

        let count = Self::sync_subscription_internal(
            inner,
            sub,
            storage,
            mako,
            download,
            &config,
            callback.as_deref(),
            cancel_token,
        )
        .await;

        if count > 0 {
            if let Some(ref cb) = callback {
                cb.on_new_works_ingested(count);
            }
        }
    }

    async fn sync_subscription_internal(
        inner: &Arc<Mutex<EngineInner>>,
        sub: WorkSubscriptionRecord,
        storage: Arc<StorageEngine>,
        mako: Arc<MakoClient>,
        download: Arc<DownloadManager>,
        config: &SubscriptionSyncConfig,
        callback: Option<&dyn SubscriptionProgressCallback>,
        cancel_token: CancellationToken,
    ) -> u32 {
        let history_id = sub.history_entry_id;
        inner.lock().active_subscription_id = Some(history_id);
        download.set_overwrite(config.overwrite);
        let subscription_type = subscription_type_name(sub.subscription_type);

        // 1. Initial Fetch State
        {
            let mut g = inner.lock();
            let state = SubscriptionFetchState {
                subscription_id: history_id,
                page: 1,
                total_fetched: 0,
                status: SubscriptionStatus::Fetching,
            };
            g.fetch_states.insert(history_id, state.clone());
            drop(g);
            if let Some(cb) = callback {
                cb.on_fetch_state_changed(state);
            }
        }

        // 2. Metadata refresh if empty
        if sub.title.is_empty() || sub.avatar.is_empty() {
            if sub.subscription_type == 0 || sub.subscription_type == 1 {
                let response = tokio::select! {
                    biased;
                    _ = cancel_token.cancelled() => None,
                    response = mako.get_user_detail(sub.id) => response.ok(),
                };
                if let Some(user_resp) = response {
                    let name = user_resp.user.name;
                    let account = user_resp.user.account;
                    let avatar = user_resp
                        .user
                        .profile_image_urls
                        .medium
                        .or(user_resp.user.profile_image_urls.px_170x170)
                        .unwrap_or_default();
                    let _ = Self::commit_metadata(&storage, &sub, name, account, avatar, callback);
                }
            }
        }

        let mut total_fetched = 0u32;
        let mut failed = false;

        // 3. Fetch stream execution
        if sub.work_kind == 2 {
            // Novel
            let mut engines = Vec::new();
            match sub.subscription_type {
                0 => {
                    engines.push(mako.novel_bookmarks(sub.id, "public".into(), None));
                    if config.my_user_id == Some(sub.id) {
                        engines.push(mako.novel_bookmarks(sub.id, "private".into(), None));
                    }
                }
                1 => engines.push(mako.novel_posted(sub.id)),
                2 => engines.push(mako.novel_series(sub.id)),
                _ => {}
            }

            'outer_novel: for engine in engines {
                // Public and private bookmarks have independent newest-first cursors.
                inner.lock().duplicate_counts.insert(history_id, 0);
                while let Some(novel) = tokio::select! {
                    biased;
                    _ = cancel_token.cancelled() => None,
                    item = engine.next() => item,
                } {
                    if cancel_token.is_cancelled() {
                        break 'outer_novel;
                    }

                    let Ok((_, payload_json)) = pixeval_storage::serialize(&pixeval_storage::ArtworkPayload::Work {
                        entry: WorkEntry::NovelWork {
                            novel: novel.clone(),
                        },
                    }) else { continue; };
                    let probe = download.plan_pixiv_probe(
                        payload_json.clone(),
                        true,
                        -1,
                        config.download_path_macro.clone(),
                        config.base_download_dir.clone(),
                        history_id,
                        subscription_type.clone(),
                    );
                    let is_real_file_present = !probe.probe_paths.is_empty()
                        && probe.probe_paths.iter().all(|path| std::path::Path::new(path).is_file());

                    let is_dup = storage
                        .download()
                        .contains_subscription_download_identity(
                            history_id,
                            novel.id.to_string(),
                            probe.destination.clone(),
                        )
                        .unwrap_or(false)
                        || is_real_file_present;

                    let is_fused = {
                        let mut g = inner.lock();
                        Self::record_work_processed_internal(&mut g, history_id, is_dup)
                    };

                    if is_dup {
                        if is_fused {
                            if let Some(cb) = callback { cb.on_duplicate_stopped(history_id, config.duplicate_stop_threshold); }
                            break;
                        }
                        continue;
                    }

                    if storage.get_subscription_by_history_id(history_id).unwrap_or(None).is_none() {
                        break 'outer_novel;
                    }

                    let destination = download.enqueue_pixiv(
                        payload_json.clone(),
                        true,
                        -1,
                        config.download_path_macro.clone(),
                        config.base_download_dir.clone(),
                        history_id,
                        subscription_type.clone(),
                    );
                    if destination.is_empty() {
                        failed = true;
                        continue;
                    }

                    total_fetched += 1;
                    let item = SubscriptionDownloadItem {
                        artwork_id: novel.id.to_string(),
                        destination,
                        work_subscription_id: history_id,
                        title: novel.title.clone(),
                        payload_json,
                        is_novel: true,
                    };

                    {
                        let mut g = inner.lock();
                        let page = (total_fetched / 30) + 1;
                        let state = SubscriptionFetchState {
                            subscription_id: history_id,
                            page,
                            total_fetched,
                            status: SubscriptionStatus::Fetching,
                        };
                        g.fetch_states.insert(history_id, state.clone());
            drop(g);
                        if let Some(cb) = callback {
                            cb.on_item_fetched(item);
                            cb.on_fetch_state_changed(state);
                        }
                    }
                }
                if engine.last_error().is_some() { failed = true; }
            }
        } else {
            // Illustration / Manga
            let mut engines = Vec::new();
            match sub.subscription_type {
                0 => {
                    engines.push(mako.work_bookmarks(sub.id, "public".into(), None));
                    if config.my_user_id == Some(sub.id) {
                        engines.push(mako.work_bookmarks(sub.id, "private".into(), None));
                    }
                }
                1 => engines.push(mako.work_posted(
                    sub.id,
                    if sub.work_kind == 1 {
                        "manga".into()
                    } else {
                        "illust".into()
                    },
                )),
                2 => engines.push(mako.work_series(sub.id)),
                _ => {}
            }

            'outer_illust: for engine in engines {
                inner.lock().duplicate_counts.insert(history_id, 0);
                while let Some(illust) = tokio::select! {
                    biased;
                    _ = cancel_token.cancelled() => None,
                    item = engine.next() => item,
                } {
                    if cancel_token.is_cancelled() {
                        break 'outer_illust;
                    }
                    if sub.subscription_type != 2
                        && (sub.work_kind == 1) != (illust.illust_type == pixeval_mako::IllustContentType::Manga)
                    {
                        continue;
                    }

                    let Ok((_, payload_json)) = pixeval_storage::serialize(&pixeval_storage::ArtworkPayload::Work {
                        entry: WorkEntry::Illust {
                            illustration: illust.clone(),
                        },
                    }) else { continue; };
                    let probe = download.plan_pixiv_probe(
                        payload_json.clone(),
                        false,
                        -1,
                        config.download_path_macro.clone(),
                        config.base_download_dir.clone(),
                        history_id,
                        subscription_type.clone(),
                    );
                    let is_real_file_present = !probe.probe_paths.is_empty()
                        && probe.probe_paths.iter().all(|path| std::path::Path::new(path).is_file());

                    let is_dup = storage
                        .download()
                        .contains_subscription_download_identity(
                            history_id,
                            illust.id.to_string(),
                            probe.destination.clone(),
                        )
                        .unwrap_or(false)
                        || is_real_file_present;

                    let is_fused = {
                        let mut g = inner.lock();
                        Self::record_work_processed_internal(&mut g, history_id, is_dup)
                    };

                    if is_dup {
                        if is_fused {
                            if let Some(cb) = callback { cb.on_duplicate_stopped(history_id, config.duplicate_stop_threshold); }
                            break;
                        }
                        continue;
                    }

                    if storage.get_subscription_by_history_id(history_id).unwrap_or(None).is_none() {
                        break 'outer_illust;
                    }

                    let destination = download.enqueue_pixiv(
                        payload_json.clone(),
                        false,
                        -1,
                        config.download_path_macro.clone(),
                        config.base_download_dir.clone(),
                        history_id,
                        subscription_type.clone(),
                    );
                    if destination.is_empty() {
                        failed = true;
                        continue;
                    }

                    total_fetched += 1;
                    let item = SubscriptionDownloadItem {
                        artwork_id: illust.id.to_string(),
                        destination,
                        work_subscription_id: history_id,
                        title: illust.title.clone(),
                        payload_json,
                        is_novel: false,
                    };

                    {
                        let mut g = inner.lock();
                        let page = (total_fetched / 30) + 1;
                        let state = SubscriptionFetchState {
                            subscription_id: history_id,
                            page,
                            total_fetched,
                            status: SubscriptionStatus::Fetching,
                        };
                        g.fetch_states.insert(history_id, state.clone());
            drop(g);
                        if let Some(cb) = callback {
                            cb.on_item_fetched(item);
                            cb.on_fetch_state_changed(state);
                        }
                    }
                }
                if engine.last_error().is_some() { failed = true; }
            }
        }

        // 4. Final state update
        if !failed && !cancel_token.is_cancelled() && storage.record_subscription_sync(history_id).is_err() {
            failed = true;
        }
        {
            let mut g = inner.lock();
            let page = (total_fetched / 30) + 1;
            let final_status = if cancel_token.is_cancelled() {
                SubscriptionStatus::Cancelled
            } else if failed {
                SubscriptionStatus::Failed
            } else {
                SubscriptionStatus::Completed
            };
            let state = SubscriptionFetchState {
                subscription_id: history_id,
                page,
                total_fetched,
                status: final_status,
            };
            g.fetch_states.insert(history_id, state.clone());
            drop(g);
            if let Some(cb) = callback {
                cb.on_fetch_state_changed(state);
            }
        }

        total_fetched
    }
}

#[cfg(test)]
mod bookmark_tests;

#[cfg(test)]
mod metadata_tests {
    use super::*;
    struct Callback { storage: Arc<StorageEngine>, observed: std::sync::Mutex<Vec<WorkSubscriptionRecord>> }
    impl SubscriptionProgressCallback for Callback {
        fn on_fetch_state_changed(&self, _: SubscriptionFetchState) {}
        fn on_subscription_updated(&self, record: WorkSubscriptionRecord) {
            let persisted = self.storage.get_subscription_by_history_id(record.history_entry_id).unwrap().unwrap();
            assert_eq!(persisted, record);
            self.observed.lock().unwrap().push(record);
        }
        fn on_item_fetched(&self, _: SubscriptionDownloadItem) {}
        fn on_duplicate_stopped(&self, _: i64, _: u32) {}
        fn on_sync_finished(&self) {}
        fn on_new_works_ingested(&self, _: u32) {}
        fn on_daemon_state_changed(&self, _: bool) {}
    }
    #[test]
    fn removing_an_active_subscription_cancels_single_and_batch_sync() {
        for request in [SyncRequestKind::Single { subscription_id: 42 }, SyncRequestKind::All] {
            let sync = SubscriptionSync::new(None, None);
            let token = CancellationToken::new();
            {
                let mut inner = sync.inner.lock();
                inner.active_request = Some(request);
                inner.active_subscription_id = Some(42);
                inner.active_sub_cancel = Some(token.clone());
            }
            sync.remove_pending_subscription(43);
            assert!(!token.is_cancelled());
            sync.remove_pending_subscription(42);
            assert!(token.is_cancelled());
        }
    }

    #[test]
    fn metadata_callback_can_read_the_committed_record() {
        let storage = Arc::new(StorageEngine::new(":memory:".into()).unwrap());
        let sub = storage.upsert_subscription(42, 0, 0, "".into(), "".into(), "".into()).unwrap();
        let callback = Callback { storage: storage.clone(), observed: Default::default() };
        let record = SubscriptionSync::commit_metadata(&storage, &sub, "name".into(), "account".into(), "avatar".into(), Some(&callback)).unwrap();
        assert_eq!(callback.observed.lock().unwrap().as_slice(), &[record]);
        storage.delete_subscription(sub.history_entry_id).unwrap();
        let replacement = storage.upsert_subscription(42, 0, 0, "replacement".into(), "".into(), "".into()).unwrap();
        assert!(SubscriptionSync::commit_metadata(&storage, &sub, "stale".into(), "".into(), "".into(), Some(&callback)).is_err());
        assert_eq!(storage.get_all_subscriptions().unwrap(), [replacement]);
    }
}
