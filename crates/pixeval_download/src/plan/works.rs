// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use pixeval_mako::{Illustration, Novel, NovelContent, WorkEntry};
use pixeval_media::UgoiraFormat;
use pixeval_novel::{
    build_epub_from_text, render_export_html_from_text, render_export_markdown_from_text,
    NovelEpubMetadataDto, NovelIllustRenderDto, NovelImageRenderDto,
};
use pixeval_storage::{
    serialize, ArtworkPayload, DownloadHistoryRecord, StorageEngine, SubscriptionDownloadHistoryRecord,
};
use tokio_util::sync::CancellationToken;

use crate::engine::key::DownloadTaskKey;
use crate::engine::manager::{DownloadManager, PageListener};
use crate::engine::state::DownloadState;
use crate::metapath::MacroContext;

use super::book::{Control, NovelAssets, WorkItem, children_from_blueprint};
use super::kinds::{
    AfterDownload, NovelBuiltIn, WorkBlueprint, build_external, codec_of,
    fill_novel_images, fill_ugoira_frames, original_ugoira_url, plan_pixiv, probe_paths,
    replan_stored, ugoira_native_format,
};
use super::snapshot::{
    state_code, state_from_code, DownloadFolderMeta, DownloadFormatEncoder, DownloadPageCallback, DownloadPageSnapshot,
    DownloadPolicy, ExternalImageRequest, FolderFetchState, PlannedDownloadProbe,
};
use super::transfer::{TransferOutcome, commit_file, download_file, remove_path};

#[uniffi::export]
impl DownloadManager {
    pub fn bind_storage(&self, storage: Arc<StorageEngine>) {
        *self.storage.write() = Some(storage);
    }

    pub fn bind_mako(&self, mako: Arc<pixeval_mako::MakoClient>) {
        *self.mako.write() = Some(mako);
    }

    pub fn set_page_callback(&self, callback: Option<Box<dyn DownloadPageCallback>>) {
        self.set_page_listener(callback.map(|callback| PageListener::Snapshot(Arc::from(callback))));
    }

    pub fn set_format_encoder(&self, encoder: Option<Box<dyn DownloadFormatEncoder>>) {
        *self.encoder.write() = encoder.map(Arc::from);
    }

    pub fn set_download_policy(&self, policy: DownloadPolicy) {
        *self.policy.write() = policy;
    }

    pub fn set_overwrite(&self, overwrite: bool) {
        self.policy.write().overwrite = overwrite;
    }

    pub fn current_page_snapshot(&self) -> DownloadPageSnapshot {
        self.book.read().snapshot()
    }

    pub fn set_subscriptions(&self, folders: Vec<DownloadFolderMeta>) {
        self.book.write().folders = folders;
        self.publish(true);
    }

    /// Keeps queued and completed files visible after the user stops their source subscription.
    pub fn snapshot_with_retained_folders(&self, subscriptions: &[DownloadFolderMeta]) -> DownloadPageSnapshot {
        self.book.read().snapshot_for(subscriptions, true)
    }

    pub fn set_folder_fetch(
        &self,
        subscription_id: i64,
        is_fetching: bool,
        fetched_count: u32,
        retry_at_timestamp: Option<i64>,
    ) {
        self.book.write().fetches.insert(
            subscription_id,
            FolderFetchState {
                is_fetching,
                fetched_count,
                retry_at_timestamp,
            },
        );
        self.publish(true);
    }

    pub fn enqueue_pixiv(
        &self,
        payload_json: String,
        is_novel: bool,
        page_index: i32,
        path_macro: String,
        base_dir: String,
        work_subscription_id: i64,
        subscription_type: String,
    ) -> String {
        let policy = self.pixiv_policy();
        let Ok(blueprint) = plan_pixiv(
            &payload_json,
            is_novel,
            page_index,
            &path_macro,
            &base_dir,
            work_subscription_id,
            &subscription_type,
            &policy,
        ) else {
            return String::new();
        };
        self.install(blueprint, work_subscription_id, true)
    }

    pub fn enqueue_illustration(
        &self,
        illustration: Illustration,
        page_index: i32,
        path_macro: String,
        base_dir: String,
        work_subscription_id: i64,
        subscription_type: String,
    ) -> String {
        let Ok((_, payload_json)) = serialize(&ArtworkPayload::Work {
            entry: WorkEntry::Illust { illustration },
        }) else { return String::new(); };
        self.enqueue_pixiv(
            payload_json,
            false,
            page_index,
            path_macro,
            base_dir,
            work_subscription_id,
            subscription_type,
        )
    }

    pub fn enqueue_novel(
        &self,
        novel: Novel,
        path_macro: String,
        base_dir: String,
        work_subscription_id: i64,
        subscription_type: String,
    ) -> String {
        let Ok((_, payload_json)) = serialize(&ArtworkPayload::Work {
            entry: WorkEntry::NovelWork { novel },
        }) else { return String::new(); };
        self.enqueue_pixiv(
            payload_json,
            true,
            -1,
            path_macro,
            base_dir,
            work_subscription_id,
            subscription_type,
        )
    }

    pub fn enqueue_payload(
        &self,
        payload: ArtworkPayload,
        page_index: i32,
        path_macro: String,
        base_dir: String,
        work_subscription_id: i64,
        subscription_type: String,
    ) -> String {
        match payload {
            ArtworkPayload::Work {
                entry: WorkEntry::Illust { illustration },
            } => self.enqueue_illustration(
                illustration,
                page_index,
                path_macro,
                base_dir,
                work_subscription_id,
                subscription_type,
            ),
            ArtworkPayload::Work {
                entry: WorkEntry::NovelWork { novel },
            } => self.enqueue_novel(
                novel,
                path_macro,
                base_dir,
                work_subscription_id,
                subscription_type,
            ),
            ArtworkPayload::Booru { post } => booru_request(post, path_macro, base_dir, work_subscription_id, subscription_type)
                .map(|request| self.enqueue_external_image(request)).unwrap_or_default(),
            ArtworkPayload::SauceNao { item } => {
                let Ok((serialize_key, payload_json)) =
                    serialize(&ArtworkPayload::SauceNao { item: item.clone() }) else { return String::new(); };
                let artwork_id = item
                    .artwork_id
                    .clone()
                    .filter(|id| !id.is_empty())
                    .unwrap_or_else(|| item.index_id.to_string());
                let website_uri = item
                    .source_url
                    .clone()
                    .or_else(|| item.ext_urls.first().cloned())
                    .unwrap_or_default();
                let original_url = if website_uri.is_empty() {
                    item.thumbnail_url.clone()
                } else {
                    website_uri.clone()
                };
                self.enqueue_external_image(ExternalImageRequest {
                    artwork_id: artwork_id.clone(),
                    title: if item.title.is_empty() {
                        item.index_name.clone()
                    } else {
                        item.title.clone()
                    },
                    author: item.author_name.clone(),
                    thumbnail_url: item.thumbnail_url.clone(),
                    website_uri,
                    app_uri: format!("pixeval://saucenao/{artwork_id}"),
                    original_url,
                    path_macro,
                    base_dir,
                    payload_json,
                    serialize_key,
                    work_subscription_id,
                    subscription_type,
                    is_r18: item.is_nsfw,
                    is_r18g: false,
                    create_date: String::new(),
                })
            }
        }
    }

    /// Enqueues a resolved source post using the profile's output macro and private destination.
    pub fn enqueue_mobile_booru(&self, post: pixeval_booru::BooruPost, path_macro: String, base_dir: String) -> Result<bool, String> {
        if post.is_banned || post.is_deleted || !post.original_url.starts_with("https://") {
            return Err("来源站未提供可下载的原图".into());
        }
        let request = booru_request(post, path_macro, base_dir, 0, String::new())?;
        let blueprint = plan_external(&request, &self.policy.read())?;
        let valid = |path: &str| Path::new(path).strip_prefix(&request.base_dir).is_ok_and(|relative|
            !relative.as_os_str().is_empty() && relative.components().all(|p| matches!(p, std::path::Component::Normal(_))));
        if !valid(&blueprint.destination) || !probe_paths(&blueprint).iter().all(|p| valid(p)) {
            return Err("下载路径必须位于当前资料的目录内".into());
        }
        for item in self.current_page_snapshot().ordinary_items {
            if item.key.destination == blueprint.destination && matches!(item.state, DownloadState::Queued | DownloadState::Running | DownloadState::Paused | DownloadState::Pending) {
                return if item.app_uri == request.app_uri { Ok(false) } else { Err("已有其他作品写入此路径".into()) };
            }
        }
        Ok(!self.install(blueprint, 0, true).is_empty())
    }

    pub fn enqueue_external_image(&self, request: ExternalImageRequest) -> String {
        let policy = self.policy.read().clone();
        let Ok(blueprint) = plan_external(&request, &policy) else {
            return String::new();
        };
        self.install(blueprint, request.work_subscription_id, true)
    }

    pub fn plan_pixiv_probe(
        &self,
        payload_json: String,
        is_novel: bool,
        page_index: i32,
        path_macro: String,
        base_dir: String,
        work_subscription_id: i64,
        subscription_type: String,
    ) -> PlannedDownloadProbe {
        let policy = self.pixiv_policy();
        match plan_pixiv(
            &payload_json,
            is_novel,
            page_index,
            &path_macro,
            &base_dir,
            work_subscription_id,
            &subscription_type,
            &policy,
        ) {
            Ok(plan) => PlannedDownloadProbe {
                destination: plan.destination.clone(),
                probe_paths: probe_paths(&plan),
            },
            Err(_) => PlannedDownloadProbe::default(),
        }
    }

    pub fn restore_histories(&self) {
        let _history = self.history_changes.lock();
        let Some(storage) = self.storage.read().clone() else {
            return;
        };
        for record in load_history(&storage) {
            self.restore_record(record, 0, String::new());
        }
        for record in load_subscription_history(&storage) {
            self.restore_record(
                HistoryRow::from_subscription(record.0),
                record.1,
                record.2,
            );
        }
        self.publish(true);
    }

    pub fn pause_work(&self, key: DownloadTaskKey) -> bool {
        let persist = {
            let mut book = self.book.write();
            let Some(work) = book.works.get_mut(&key) else {
                return false;
            };
            let (state, _, _, _, _, _) = work.presentation();
            if !matches!(state, DownloadState::Queued | DownloadState::Running) {
                return false;
            }
            work.control = Control::Pause;
            work.token.cancel();
            for child in &mut work.children {
                if matches!(child.state, DownloadState::Queued | DownloadState::Running) {
                    child.state = DownloadState::Paused;
                }
            }
            work.state = DownloadState::Paused;
            work.pending = false;
            work.is_processing = false;
            work.initialized = true;
            Persist::from_work(work)
        };
        self.persist_state(&persist);
        self.publish(true);
        true
    }

    pub fn resume_work(&self, key: DownloadTaskKey) -> bool {
        let (generation, persist) = {
            let mut book = self.book.write();
            let Some(work) = book.works.get_mut(&key) else {
                return false;
            };
            let (state, _, _, _, _, _) = work.presentation();
            if state != DownloadState::Paused && work.state != DownloadState::Paused {
                return false;
            }
            work.control = Control::Run;
            work.token = CancellationToken::new();
            work.generation = self.next_generation.fetch_add(1, Ordering::Relaxed);
            work.pending = false;
            work.error = None;
            for child in &mut work.children {
                if child.state == DownloadState::Paused {
                    child.state = DownloadState::Queued;
                    child.error = None;
                }
            }
            work.state = DownloadState::Queued;
            work.initialized = !work.children.is_empty() || !work.blueprint.defer_ugoira && !work.blueprint.defer_novel;
            (work.generation, Persist::from_work(work))
        };
        self.persist_state(&persist);
        self.spawn_work(key, generation);
        self.publish(true);
        true
    }

    pub fn cancel_work(&self, key: DownloadTaskKey) -> bool {
        let (persist, temps) = {
            let mut book = self.book.write();
            let Some(work) = book.works.get_mut(&key) else {
                return false;
            };
            let (state, _, _, _, _, _) = work.presentation();
            if !matches!(
                state,
                DownloadState::Queued | DownloadState::Running | DownloadState::Paused | DownloadState::Pending
            ) {
                return false;
            }
            work.control = Control::Cancel;
            work.token.cancel();
            let mut temps = Vec::new();
            for child in &mut work.children {
                if child.state != DownloadState::Completed {
                    temps.push(child.destination.clone());
                    child.state = DownloadState::Cancelled;
                }
            }
            work.state = DownloadState::Cancelled;
            work.pending = false;
            work.is_processing = false;
            work.initialized = true;
            (Persist::from_work(work), temps)
        };
        Self::spawn_worker(async move {
            for path in temps {
                remove_path(&format!("{path}.pixevaldownloading"));
            }
        });
        self.persist_state(&persist);
        self.publish(true);
        true
    }

    pub fn reset_work(&self, key: DownloadTaskKey) -> bool {
        self.restart_work(key, true, None)
    }


    pub fn remove_work(&self, key: DownloadTaskKey, delete_local_files: bool) -> bool {
        self.remove_work_with_cleanup(key, delete_local_files).is_some()
    }

    /// None if the record was absent; otherwise whether all requested files were removed.
    pub fn remove_work_with_cleanup(&self, key: DownloadTaskKey, delete_local_files: bool) -> Option<bool> {
        let _history = self.history_changes.lock();
        let (removed, cleaned) = {
            let mut book = self.book.write();
            let work = book.works.remove(&key)?;
            work.token.cancel();
            book.order.retain(|existing| existing != &key);
            let cleaned = !delete_local_files || delete_local_work(&work);
            (Persist::from_work(&work), cleaned)
        };
        self.delete_history(&removed);
        self.publish(true);
        Some(cleaned)
    }

    pub fn remove_subscription(&self, subscription_id: i64) {
        let _history = self.history_changes.lock();
        let mut removed = Vec::new();
        {
            let mut book = self.book.write();
            book.folders.retain(|folder| folder.subscription_id != subscription_id);
            book.fetches.remove(&subscription_id);
            let keys: Vec<_> = book
                .works
                .iter()
                .filter(|(_, work)| work.subscription_id == subscription_id)
                .map(|(key, _)| key.clone())
                .collect();
            for key in keys {
                if let Some(work) = book.works.remove(&key) {
                    work.token.cancel();
                    removed.push(Persist::from_work(&work));
                }
                book.order.retain(|existing| existing != &key);
            }
        }
        if let Some(storage) = self.storage.read().clone() {
            let _ = storage.download().delete_subscription_downloads_by_work_subscription_id(subscription_id);
        }
        let _ = removed;
        self.publish(true);
    }
}

impl DownloadManager {
    /// Forgets queued and completed work but keeps subscription definitions and output files.
    pub fn clear_work_history(&self) -> Result<(), String> {
        let _history = self.history_changes.lock();
        let storage = self.storage.read().clone().ok_or("Download storage is unavailable")?;
        storage.download().clear_all_download_history(|| {
            let mut book = self.book.write();
            for (_, work) in book.works.drain() {
                work.token.cancel();
            }
            book.order.clear();
        }).map_err(|error| error.to_string())?;
        drop(_history);
        self.publish(true);
        Ok(())
    }

    /// Number of transfers or conversions still requiring a platform execution grant.
    pub fn ongoing_work_count(&self) -> usize {
        self.book.read().works.values().filter(|item| item.needs_execution()).count()
    }

    pub fn ongoing_subscription_keys(&self) -> Vec<DownloadTaskKey> {
        self.book.read().works.values()
            .filter(|item| item.subscription_id > 0 && item.needs_execution())
            .map(|item| item.key.clone()).collect()
    }

    /// Retry a failed or cancelled task without restarting a completed output.
    /// Resets only files confined to this private library and not in use by another task.
    pub fn reset_work_in_library(&self, key: DownloadTaskKey, root: &std::path::Path) -> bool {
        self.restart_work(key, true, Some(root))
    }

    pub fn retry_failed_work(&self, key: DownloadTaskKey) -> bool {
        self.restart_work(key, false, None)
    }

    /// Takes one ordered view of the current book without copying the queue presentation.
    pub fn completed_outputs(
        &self,
        subscription_ids: impl IntoIterator<Item = i64>,
        cancelled: impl Fn() -> bool,
    ) -> Option<Vec<super::CompletedOutput>> {
        let book = self.book.read();
        let mut outputs = Vec::new();
        let mut folders = std::collections::BTreeMap::<i64, Vec<_>>::new();
        for key in &book.order {
            let Some(work) = book.works.get(key) else {
                continue;
            };
            if cancelled() {
                return None;
            }
            if work.presentation().0 != DownloadState::Completed {
                continue;
            }
            let blueprint = &work.blueprint;
            let output = super::CompletedOutput {
                open_destination: blueprint.open_destination.clone(),
                title: blueprint.title.clone(),
                author: blueprint.author.clone(),
                ugoira_zip: matches!(&blueprint.after, AfterDownload::SaveUgoiraZip { .. }),
            };
            if work.subscription_id == 0 {
                outputs.push(output);
            } else {
                folders
                    .entry(work.subscription_id)
                    .or_default()
                    .push(output);
            }
        }
        drop(book);

        // Match the queue's ordinary, listed and removed subscription order.
        for id in subscription_ids {
            if let Some(mut items) = folders.remove(&id) {
                outputs.append(&mut items);
            }
        }
        outputs.extend(folders.into_values().flatten());
        Some(outputs)
    }

    /// A raw animation archive requires its timing file to play as an animation.
    pub fn is_ugoira_zip(&self, key: &DownloadTaskKey) -> bool {
        self.book.read().works.get(key).is_some_and(|work| matches!(&work.blueprint.after, AfterDownload::SaveUgoiraZip { .. }))
    }

    fn restart_work(
        &self,
        key: DownloadTaskKey,
        include_completed: bool,
        root: Option<&std::path::Path>,
    ) -> bool {
        let generation = {
            let mut book = self.book.write();
            if root.is_some_and(|root| !super::outputs::reset_allowed(&book, &key, root)) {
                return false;
            }
            let Some(work) = book.works.get_mut(&key) else {
                return false;
            };
            let (state, _, _, _, _, _) = work.presentation();
            match state {
                DownloadState::Error | DownloadState::Cancelled => {}
                DownloadState::Completed if include_completed => {}
                _ => return false,
            }
            let only_errors = state == DownloadState::Error;
            if !matches!(work.blueprint.after, AfterDownload::SaveUgoiraZip { .. }) { delete_final_output(work); }
            work.control = Control::Run;
            work.token = CancellationToken::new();
            work.generation = self.next_generation.fetch_add(1, Ordering::Relaxed);
            work.pending = false;
            work.error = None;
            work.is_processing = false;
            if work.blueprint.defer_ugoira || work.blueprint.defer_novel {
                work.children.clear();
                work.initialized = false;
            }
            for child in &mut work.children {
                let redo = !only_errors || child.state == DownloadState::Error || child.error.is_some();
                if redo {
                    remove_path(&child.destination);
                    child.state = DownloadState::Queued;
                    child.progress = 0.0;
                    child.error = None;
                    child.skipped = false;
                }
            }
            work.state = DownloadState::Queued;
            let generation = work.generation;
            let persist = Persist::from_work(work);
            drop(book);
            self.persist_state(&persist);
            generation
        };
        self.spawn_work(key, generation);
        self.publish(true);
        true
    }

    pub fn supports_mp4_export(&self) -> bool {
        self.encoder.read().is_some() || pixeval_media::is_mp4_supported()
    }

    fn pixiv_policy(&self) -> DownloadPolicy {
        let mut policy = self.policy.read().clone();
        if policy.ugoira_format == "Mp4" && !self.supports_mp4_export() {
            policy.ugoira_format = "Original".into();
        }
        policy
    }

    fn install(&self, blueprint: WorkBlueprint, subscription_id: i64, start: bool) -> String {
        let _history = self.history_changes.lock();
        let destination = blueprint.destination.clone();
        let key = work_key(&destination, &blueprint.artwork_id, subscription_id);
        let generation = {
            let mut book = self.book.write();
            let next_generation = self.next_generation.fetch_add(1, Ordering::Relaxed);
            if let Some(old) = book.works.get(&key) {
                old.token.cancel();
            }
            let mut item = WorkItem::fresh(key.clone(), blueprint, subscription_id);
            item.generation = next_generation;
            let persist = Persist::from_work(&item);
            book.insert_front(key.clone());
            book.works.insert(key.clone(), item);
            drop(book);
            self.write_history_full(&persist);
            next_generation
        };
        if start {
            self.spawn_work(key, generation);
        }
        self.publish(true);
        destination
    }

    fn restore_record(&self, row: HistoryRow, subscription_id: i64, artwork_fallback: String) {
        let payload = row.payload_json.clone().unwrap_or_default();
        let format_token = row.format_token.clone().unwrap_or_else(|| "Original".to_string());
        let planned = replan_stored(&payload, &row.destination, &format_token, row.serialize_key.as_deref());
        let restore_error = planned.as_ref().err().cloned();
        let mut blueprint = planned.unwrap_or_else(|_| build_external(
            row.id.clone(), row.id.clone(), String::new(), String::new(), String::new(),
            String::new(), String::new(), payload.clone(), row.serialize_key.clone().unwrap_or_default(),
            row.destination.clone(), format_token.clone()));
        // Older mobile builds persisted Zip/Cbz while writing loose pages. Keep
        // those completed downloads accessible without repacking the user's files.
        if state_from_code(row.state) == DownloadState::Completed
            && matches!(&blueprint.after, AfterDownload::PackManga { staging: Some(_), .. })
            && !Path::new(&blueprint.open_destination).is_file()
        {
            if let Ok(loose) = replan_stored(&payload, &row.destination, "Original", row.serialize_key.as_deref()) {
                if loose.files.iter().any(|page| Path::new(&page.destination).is_file()) {
                    blueprint = loose;
                }
            }
        }
        if blueprint.artwork_id.is_empty() {
            blueprint.artwork_id = if artwork_fallback.is_empty() {
                row.id.clone()
            } else {
                artwork_fallback
            };
        }
        if blueprint.title.is_empty() {
            blueprint.title = blueprint.artwork_id.clone();
        }
        let key = work_key(&blueprint.destination, &blueprint.artwork_id, subscription_id);
        let state = if restore_error.is_some() {
            DownloadState::Error
        } else {
            match state_from_code(row.state) {
                // A fresh process has no worker for an interrupted transfer or conversion.
                DownloadState::Running | DownloadState::Pending => DownloadState::Queued,
                state => state,
            }
        };
        let mut item = WorkItem::fresh(key.clone(), blueprint, subscription_id);
        item.generation = self.next_generation.fetch_add(1, Ordering::Relaxed);
        item.state = state;
        item.error = restore_error.or(row.error_message.clone());
        item.control = if state == DownloadState::Paused {
            Control::Pause
        } else {
            Control::Run
        };
        if state == DownloadState::Completed && !item.blueprint.defer_ugoira && !item.blueprint.defer_novel {
            item.initialized = true;
            for child in &mut item.children {
                child.state = DownloadState::Completed;
                child.progress = 100.0;
                child.skipped = true;
            }
        }
        let start = state == DownloadState::Queued;
        let generation = item.generation;
        {
            let mut book = self.book.write();
            if book.works.contains_key(&key) {
                return;
            }
            book.insert_back(key.clone());
            book.works.insert(key.clone(), item);
        }
        if start {
            self.spawn_work(key, generation);
        }
    }

    fn spawn_work(&self, key: DownloadTaskKey, generation: u64) {
        let weak = self.me.clone();
        Self::spawn_worker(async move {
            run_work(weak, key, generation).await;
        });
    }

    /// Receives the same coalesced invalidations as the foreign page callback.
    /// The mobile queue reads the latest state after waking, as workers may notify out of order.
    pub fn watch_page_changes(&self) -> tokio::sync::watch::Receiver<()> {
        let (sender, receiver) = tokio::sync::watch::channel(());
        self.set_page_listener(Some(PageListener::Changes(sender)));
        receiver
    }

    fn set_page_listener(&self, listener: Option<PageListener>) {
        // A foreign listener's destructor may reenter the manager.
        let previous = std::mem::replace(&mut *self.page_callback.write(), listener);
        drop(previous);
    }

    fn publish(&self, immediate: bool) {
        if immediate {
            self.emit_snapshot();
            return;
        }
        if self.snapshot_emit_scheduled.swap(true, Ordering::AcqRel) {
            return;
        }
        let weak = self.me.clone();
        Self::spawn_worker(async move {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            let Some(manager) = weak.upgrade() else {
                return;
            };
            manager.snapshot_emit_scheduled.store(false, Ordering::Release);
            manager.emit_snapshot();
        });
    }

    fn emit_snapshot(&self) {
        let changes = match self.page_callback.read().as_ref() {
            None => return,
            Some(PageListener::Changes(sender)) => Some(sender.clone()),
            Some(PageListener::Snapshot(_)) => None,
        };
        if let Some(sender) = changes {
            sender.send_replace(());
            return;
        }

        let snapshot = self.book.read().snapshot();
        // Resolve the active listener again after collecting the potentially large snapshot.
        let listener = self.page_callback.read().clone();
        match listener {
            Some(PageListener::Snapshot(callback)) => callback.on_page_snapshot(snapshot),
            Some(PageListener::Changes(sender)) => { sender.send_replace(()); }
            None => {}
        }
    }

    fn overwrite(&self) -> bool {
        self.policy.read().overwrite
    }

    fn is_running(&self, key: &DownloadTaskKey, generation: u64) -> bool {
        let book = self.book.read();
        let Some(work) = book.works.get(key) else {
            return false;
        };
        work.generation == generation && work.control == Control::Run
    }

    fn write_history_full(&self, persist: &Persist) {
        let Some(storage) = self.storage.read().clone() else {
            return;
        };
        let state = state_code(persist.state);
        if persist.subscription_id == 0 {
            let _ = storage.download().add_or_replace_download_history(
                persist.artwork_id.clone(),
                Some(persist.serialize_key.clone()),
                persist.destination.clone(),
                state,
                Some(persist.format_token.clone()),
                persist.error.clone(),
                persist.payload_json.clone(),
            );
        } else {
            let _ = storage.download().add_or_replace_subscription_download_history(
                persist.artwork_id.clone(),
                Some(persist.serialize_key.clone()),
                persist.destination.clone(),
                state,
                Some(persist.format_token.clone()),
                persist.error.clone(),
                persist.subscription_id,
                persist.artwork_id.clone(),
                persist.payload_json.clone(),
            );
        }
    }

    fn persist_state(&self, persist: &Persist) {
        let _history = self.history_changes.lock();
        let key = work_key(&persist.destination, &persist.artwork_id, persist.subscription_id);
        if !self.book.read().works.get(&key).is_some_and(|work|
            work.generation == persist.generation && work.state == persist.state
        ) {
            return;
        }
        let Some(storage) = self.storage.read().clone() else {
            return;
        };
        let state = state_code(persist.state);
        if persist.subscription_id == 0 {
            let _ = storage.download().update_download_history_state(persist.destination.clone(), state, persist.error.clone());
        } else {
            let _ = storage.download().update_subscription_download_history_state(
                persist.subscription_id,
                persist.artwork_id.clone(),
                persist.destination.clone(),
                state,
                persist.error.clone(),
            );
        }
    }

    fn delete_history(&self, persist: &Persist) {
        let Some(storage) = self.storage.read().clone() else {
            return;
        };
        if persist.subscription_id == 0 {
            let _ = storage.download().try_delete_download_history_by_destination(persist.destination.clone());
        } else {
            let _ = storage.download().try_delete_subscription_download_by_identity(
                persist.subscription_id,
                persist.artwork_id.clone(),
                persist.destination.clone(),
            );
        }
    }
}

struct Persist {
    generation: u64,
    subscription_id: i64,
    artwork_id: String,
    destination: String,
    state: DownloadState,
    error: Option<String>,
    serialize_key: String,
    format_token: String,
    payload_json: String,
}

impl Persist {
    fn from_work(work: &WorkItem) -> Self {
        Self {
            generation: work.generation,
            subscription_id: work.subscription_id,
            artwork_id: work.blueprint.artwork_id.clone(),
            destination: work.blueprint.destination.clone(),
            state: work.state,
            error: work.error.clone(),
            serialize_key: work.blueprint.serialize_key.clone(),
            format_token: work.blueprint.format_token.clone(),
            payload_json: work.blueprint.payload_json.clone(),
        }
    }
}

struct HistoryRow {
    id: String,
    serialize_key: Option<String>,
    destination: String,
    state: u32,
    format_token: Option<String>,
    error_message: Option<String>,
    payload_json: Option<String>,
}

impl HistoryRow {
    fn from_download(record: DownloadHistoryRecord) -> Self {
        Self {
            id: record.id,
            serialize_key: record.serialize_key,
            destination: record.destination,
            state: record.state,
            format_token: record.format_token,
            error_message: record.error_message,
            payload_json: record.payload_json,
        }
    }

    fn from_subscription(record: SubscriptionDownloadHistoryRecord) -> Self {
        Self {
            id: record.artwork_id.clone(),
            serialize_key: record.serialize_key,
            destination: record.destination,
            state: record.state,
            format_token: record.format_token,
            error_message: record.error_message,
            payload_json: record.payload_json,
        }
    }
}

fn load_history(storage: &StorageEngine) -> Vec<HistoryRow> {
    let mut rows = Vec::new();
    let mut cursor = None;
    loop {
        let Ok(page) = storage.download().stream_download_history_cursor(cursor, 200) else {
            break;
        };
        if page.is_empty() {
            break;
        }
        cursor = page.last().map(|record| record.history_entry_id);
        let count = page.len();
        rows.extend(page.into_iter().map(HistoryRow::from_download));
        if count < 200 {
            break;
        }
    }
    rows
}

fn load_subscription_history(storage: &StorageEngine) -> Vec<(SubscriptionDownloadHistoryRecord, i64, String)> {
    let mut rows = Vec::new();
    let mut cursor = None;
    loop {
        let Ok(page) = storage.download().stream_subscription_download_history_cursor(cursor, 200) else {
            break;
        };
        if page.is_empty() {
            break;
        }
        cursor = page.last().map(|record| record.history_entry_id);
        let count = page.len();
        rows.extend(page.into_iter().map(|record| {
            let subscription_id = record.work_subscription_id;
            let artwork_id = record.artwork_id.clone();
            (record, subscription_id, artwork_id)
        }));
        if count < 200 {
            break;
        }
    }
    rows
}

fn work_key(destination: &str, artwork_id: &str, subscription_id: i64) -> DownloadTaskKey {
    DownloadTaskKey {
        destination: destination.to_string(),
        work_subscription_id: if subscription_id == 0 { 0 } else { subscription_id as i32 },
        artwork_id: Some(artwork_id.to_string()),
    }
}

fn booru_request(post: pixeval_booru::BooruPost, path_macro: String, base_dir: String, work_subscription_id: i64, subscription_type: String) -> Result<ExternalImageRequest, String> {
    let (serialize_key, payload_json) = serialize(&ArtworkPayload::Booru { post: post.clone() }).map_err(|e| e.to_string())?;
    let original_url = if post.original_url.is_empty() {
        post.sample_url.clone().or(post.preview_url.clone()).unwrap_or_default()
    } else {
        post.original_url.clone()
    };
    let rating = post.rating.to_ascii_lowercase();
    let website_uri = match post.platform.as_str() {
        "gelbooru" => format!("https://gelbooru.com/index.php?page=post&s=view&id={}", post.id),
        "sankaku" => format!("https://chan.sankakucomplex.com/posts/show/{}", post.id),
        "yandere" => format!("https://yande.re/post/show/{}", post.id),
        "rule34" => format!("https://rule34.xxx/index.php?page=post&s=view&id={}", post.id),
        _ => format!("https://danbooru.donmai.us/posts/{}", post.id),
    };
    Ok(ExternalImageRequest {
        artwork_id: post.id.clone(),
        title: post.source.clone().unwrap_or_default(),
        author: post.uploader_name.clone(),
        thumbnail_url: post
            .preview_url
            .clone()
            .or(post.sample_url.clone())
            .unwrap_or_else(|| post.original_url.clone()),
        website_uri,
        app_uri: format!("pixeval://{}/{}", post.platform.as_str(), post.id),
        original_url,
        path_macro,
        base_dir,
        payload_json,
        serialize_key,
        work_subscription_id,
        subscription_type,
        is_r18: rating == "explicit" || rating == "e",
        is_r18g: false,
        create_date: post.created_at,
    })
}

fn plan_external(request: &ExternalImageRequest, policy: &DownloadPolicy) -> Result<WorkBlueprint, String> {
    let mut context = MacroContext::default();
    context.artwork_id = request.artwork_id.clone();
    context.title = request.title.clone();
    context.author_names = vec![request.author.clone()];
    context.create_date = request.create_date.clone();
    context.image_type = "SingleImage".to_string();
    context.is_r18 = request.is_r18;
    context.is_r18g = request.is_r18g;
    context.set_index = -1;
    if request.work_subscription_id != 0 {
        context.work_subscription_id = Some(request.work_subscription_id);
    }
    if !request.subscription_type.is_empty() {
        context.work_subscription_type = Some(request.subscription_type.clone());
    }
    let destination = super::kinds::reduce_destination(&request.path_macro, &request.base_dir, &context)?;
    Ok(build_external(
        request.artwork_id.clone(),
        request.title.clone(),
        request.author.clone(),
        request.thumbnail_url.clone(),
        request.website_uri.clone(),
        request.app_uri.clone(),
        request.original_url.clone(),
        request.payload_json.clone(),
        request.serialize_key.clone(),
        destination,
        policy.illustration_format.clone(),
    ))
}

async fn run_work(weak: std::sync::Weak<DownloadManager>, key: DownloadTaskKey, generation: u64) {
    let Some(manager) = weak.upgrade() else {
        return;
    };
    if !manager.is_running(&key, generation) {
        return;
    }
    if let Err(err) = prepare(&manager, &key, generation).await {
        if manager.is_running(&key, generation) {
            fail_work(&manager, &key, generation, err);
        }
        return;
    }
    if !manager.is_running(&key, generation) {
        return;
    }
    if skip_final_output(&manager, &key, generation) {
        return;
    }
    let jobs = {
        let book = manager.book.read();
        let Some(work) = book.works.get(&key) else {
            return;
        };
        work.children
            .iter()
            .enumerate()
            .filter(|(_, child)| child.state == DownloadState::Queued)
            .map(|(index, child)| (index, child.url.clone(), child.destination.clone()))
            .collect::<Vec<_>>()
    };
    let mut joins = Vec::new();
    for (index, url, destination) in jobs {
        let weak = weak.clone();
        let key = key.clone();
        joins.push(tokio::spawn(async move {
            download_child(weak, key, generation, index, url, destination).await;
        }));
    }
    for join in joins {
        let _ = join.await;
    }
    let Some(manager) = weak.upgrade() else {
        return;
    };
    if !manager.is_running(&key, generation) {
        return;
    }
    if !all_children_completed(&manager, &key) {
        settle_incomplete(&manager, &key, generation);
        return;
    }
    mark_pending(&manager, &key, generation);
    if !manager.is_running(&key, generation) {
        return;
    }
    if let Err(err) = post_process(&manager, &key, generation).await {
        if manager.is_running(&key, generation) {
            fail_work(&manager, &key, generation, err);
        }
        return;
    }
    if manager.is_running(&key, generation) {
        complete_work(&manager, &key, generation);
    }
}

async fn prepare(manager: &DownloadManager, key: &DownloadTaskKey, generation: u64) -> Result<(), String> {
    let (defer_ugoira, defer_novel, artwork_id, payload) = {
        let book = manager.book.read();
        let Some(work) = book.works.get(key) else {
            return Ok(());
        };
        if work.generation != generation {
            return Ok(());
        }
        (
            work.blueprint.defer_ugoira,
            work.blueprint.defer_novel,
            work.blueprint.artwork_id.clone(),
            work.blueprint.payload_json.clone(),
        )
    };

    if defer_ugoira {
        let mako = manager.mako.read().clone().ok_or_else(|| "Pixiv client is not available".to_string())?;
        let id = artwork_id.parse::<i64>().map_err(|_| "Invalid illustration id".to_string())?;
        let metadata = mako.get_ugoira_metadata(id).await.map_err(|err| err.to_string())?;
        let illust: Illustration = serde_json::from_str(&payload).map_err(|err| format!("Invalid artwork payload: {err}"))?;
        let original = original_ugoira_url(&illust);
        let mut book = manager.book.write();
        let Some(work) = book.works.get_mut(key) else {
            return Ok(());
        };
        if work.generation != generation {
            return Ok(());
        }
        if matches!(&work.blueprint.after, AfterDownload::SaveUgoiraZip { .. })
            && (metadata.zip_urls.medium.trim().is_empty() || metadata.frames.is_empty())
        {
            return Err("Pixiv 未返回原始动图 ZIP 或帧时序".into());
        }
        fill_ugoira_frames(&mut work.blueprint, &original, &metadata);
        work.children = children_from_blueprint(&work.blueprint);
    }

    if defer_novel {
        let mako = manager.mako.read().clone().ok_or_else(|| "Pixiv client is not available".to_string())?;
        let novel: Novel = serde_json::from_str(&payload).map_err(|err| format!("Invalid artwork payload: {err}"))?;
        let mut content = mako.get_novel_content_structured(novel.id).await.map_err(|err| err.to_string())?;
        if content.title.trim().is_empty() {
            content.title = novel.title.clone();
        }
        if content.cover_url.trim().is_empty() {
            content.cover_url = novel
                .image_urls
                .square_medium
                .clone()
                .or(novel.image_urls.medium.clone())
                .unwrap_or_default();
        }
        if content.user_id == 0 {
            content.user_id = novel.user.id;
        }
        let mut book = manager.book.write();
        let Some(work) = book.works.get_mut(key) else {
            return Ok(());
        };
        if work.generation != generation {
            return Ok(());
        }
        fill_novel_images(&mut work.blueprint, &content);
        work.children = children_from_blueprint(&work.blueprint);
        let assets = NovelAssets {
            text: content.text.clone(),
            title: if content.title.is_empty() { novel.title.clone() } else { content.title.clone() },
            author: novel.user.name.clone(),
            language: if content.language.is_empty() { "ja".to_string() } else { content.language.clone() },
            caption: content.caption.clone(),
            content: Some(content),
        };
        if work.blueprint.title.is_empty() {
            work.blueprint.title = assets.title.clone();
        }
        work.novel = Some(Arc::new(assets));
    }

    {
        let mut book = manager.book.write();
        let Some(work) = book.works.get_mut(key) else {
            return Ok(());
        };
        if work.generation != generation {
            return Ok(());
        }
        if work.children.is_empty() {
            work.children = children_from_blueprint(&work.blueprint);
        }
        work.initialized = true;
        if work.control == Control::Run {
            work.state = if work.children.is_empty() {
                DownloadState::Pending
            } else {
                DownloadState::Running
            };
        }
    }
    manager.publish(true);
    Ok(())
}

fn skip_final_output(manager: &DownloadManager, key: &DownloadTaskKey, generation: u64) -> bool {
    let overwrite = manager.overwrite();
    let mut book = manager.book.write();
    let Some(work) = book.works.get_mut(key) else {
        return false;
    };
    if work.generation != generation || !work.blueprint.skip_when_exists || overwrite {
        return false;
    }
    if !final_file_exists(&work.blueprint) {
        return false;
    }
    for child in &mut work.children {
        child.state = DownloadState::Completed;
        child.progress = 100.0;
        child.skipped = true;
    }
    work.initialized = true;
    work.pending = false;
    work.state = DownloadState::Completed;
    work.error = None;
    let persist = Persist::from_work(work);
    drop(book);
    manager.persist_state(&persist);
    manager.publish(true);
    true
}

fn final_file_exists(blueprint: &WorkBlueprint) -> bool {
    match &blueprint.after {
        AfterDownload::PackManga { archive_path, .. } => Path::new(archive_path).is_file(),
        AfterDownload::WriteNovel(output) => Path::new(&output.novel_file).is_file(),
        AfterDownload::SynthesizeUgoira { destination, .. } | AfterDownload::EncodeUgoira { destination, .. } => {
            Path::new(destination).is_file()
        }
        _ => false,
    }
}

async fn download_child(
    weak: std::sync::Weak<DownloadManager>,
    key: DownloadTaskKey,
    generation: u64,
    index: usize,
    url: String,
    destination: String,
) {
    let Some(manager) = weak.upgrade() else {
        return;
    };
    if !manager.is_running(&key, generation) {
        return;
    }
    let client = manager.client.read().clone();
    let overwrite = manager.overwrite();
    let token = {
        let book = manager.book.read();
        let Some(work) = book.works.get(&key) else {
            return;
        };
        work.token.clone()
    };
    let weak_progress = weak.clone();
    let key_progress = key.clone();
    let outcome = download_file(
        &client,
        &manager.semaphore,
        &token,
        &url,
        &destination,
        overwrite,
        |progress| {
            let Some(manager) = weak_progress.upgrade() else {
                return;
            };
            set_child_progress(&manager, &key_progress, generation, index, progress);
        },
    )
    .await;
    let Some(manager) = weak.upgrade() else {
        return;
    };
    apply_child_outcome(&manager, &key, generation, index, outcome);
}

fn set_child_progress(manager: &DownloadManager, key: &DownloadTaskKey, generation: u64, index: usize, progress: f64) {
    let immediate = {
        let mut book = manager.book.write();
        let Some(work) = book.works.get_mut(key) else {
            return;
        };
        if work.generation != generation || work.control != Control::Run {
            return;
        }
        let Some(child) = work.children.get_mut(index) else {
            return;
        };
        let started = child.state == DownloadState::Queued;
        if child.state == DownloadState::Completed || !started && (progress - child.progress).abs() < 1.0 && progress < 100.0 {
            return;
        }
        child.progress = progress;
        if started {
            child.state = DownloadState::Running;
            work.state = DownloadState::Running;
        }
        started
    };
    manager.publish(immediate);
}

fn apply_child_outcome(
    manager: &DownloadManager,
    key: &DownloadTaskKey,
    generation: u64,
    index: usize,
    outcome: TransferOutcome,
) {
    let mut book = manager.book.write();
    let Some(work) = book.works.get_mut(key) else {
        return;
    };
    if work.generation != generation {
        return;
    }
    let Some(child) = work.children.get_mut(index) else {
        return;
    };
    match work.control {
        Control::Pause => {
            if matches!(outcome, TransferOutcome::Completed { .. }) {
                child.state = DownloadState::Completed;
                child.progress = 100.0;
                child.skipped = matches!(outcome, TransferOutcome::Completed { skipped: true });
            } else if child.state != DownloadState::Completed {
                child.state = DownloadState::Paused;
            }
        }
        Control::Cancel => {
            if child.state != DownloadState::Completed {
                child.state = DownloadState::Cancelled;
            }
        }
        Control::Run => match outcome {
            TransferOutcome::Completed { skipped } => {
                child.state = DownloadState::Completed;
                child.progress = 100.0;
                child.skipped = skipped;
                child.error = None;
            }
            TransferOutcome::Failed(message) => {
                child.state = DownloadState::Error;
                child.error = Some(message);
            }
            TransferOutcome::Cancelled => {
                if child.state != DownloadState::Completed {
                    child.state = DownloadState::Paused;
                }
            }
        },
    }
    if work.control == Control::Run {
        if work.error.is_none() {
            work.error = work.children.iter().find_map(|child| child.error.clone());
        }
        let (state, _, _, _, _, _) = work.presentation();
        if !work.pending {
            work.state = state;
        }
    }
    drop(book);
    manager.publish(false);
}

fn all_children_completed(manager: &DownloadManager, key: &DownloadTaskKey) -> bool {
    let book = manager.book.read();
    let Some(work) = book.works.get(key) else {
        return false;
    };
    work.children.iter().all(|child| child.state == DownloadState::Completed)
}

fn settle_incomplete(manager: &DownloadManager, key: &DownloadTaskKey, generation: u64) {
    let persist = {
        let mut book = manager.book.write();
        let Some(work) = book.works.get_mut(key) else {
            return;
        };
        if work.generation != generation || work.control != Control::Run {
            return;
        }
        let (state, _, _, _, _, _) = work.presentation();
        work.state = state;
        work.pending = false;
        work.is_processing = false;
        if work.error.is_none() {
            work.error = work.children.iter().find_map(|child| child.error.clone());
        }
        Persist::from_work(work)
    };
    if matches!(persist.state, DownloadState::Error | DownloadState::Cancelled | DownloadState::Paused | DownloadState::Completed) {
        manager.persist_state(&persist);
    }
    manager.publish(true);
}

fn mark_pending(manager: &DownloadManager, key: &DownloadTaskKey, generation: u64) {
    {
        let mut book = manager.book.write();
        let Some(work) = book.works.get_mut(key) else {
            return;
        };
        if work.generation != generation || work.control != Control::Run {
            return;
        }
        work.pending = true;
        work.is_processing = true;
        work.state = DownloadState::Pending;
    }
    manager.publish(true);
}

fn complete_work(manager: &DownloadManager, key: &DownloadTaskKey, generation: u64) {
    let persist = {
        let mut book = manager.book.write();
        let Some(work) = book.works.get_mut(key) else {
            return;
        };
        if work.generation != generation || work.control != Control::Run {
            return;
        }
        work.pending = false;
        work.is_processing = false;
        work.error = None;
        work.state = DownloadState::Completed;
        for child in &mut work.children {
            child.state = DownloadState::Completed;
            child.progress = 100.0;
        }
        Persist::from_work(work)
    };
    manager.persist_state(&persist);
    manager.publish(true);
}

fn fail_work(manager: &DownloadManager, key: &DownloadTaskKey, generation: u64, message: String) {
    let persist = {
        let mut book = manager.book.write();
        let Some(work) = book.works.get_mut(key) else {
            return;
        };
        if work.generation != generation || work.control != Control::Run {
            return;
        }
        work.pending = false;
        work.is_processing = false;
        work.error = Some(message);
        work.state = DownloadState::Error;
        Persist::from_work(work)
    };
    manager.persist_state(&persist);
    manager.publish(true);
}

async fn post_process(manager: &DownloadManager, key: &DownloadTaskKey, generation: u64) -> Result<(), String> {
    let job = {
        let book = manager.book.read();
        let Some(work) = book.works.get(key) else {
            return Ok(());
        };
        if work.generation != generation || work.control != Control::Run {
            return Ok(());
        }
        AfterJob::from_work(work)
    };
    if job.token.is_cancelled() {
        return Ok(());
    }
    let overwrite = manager.overwrite();
    let encoder = manager.encoder.read().clone();
    tokio::task::spawn_blocking(move || execute_after(job, overwrite, encoder))
        .await
        .map_err(|err| err.to_string())?
}

struct AfterJob {
    after: AfterDownload,
    token: CancellationToken,
    children: Vec<(String, bool)>,
    delays_ms: Vec<u32>,
    novel: Option<Arc<NovelAssets>>,
    novel_id: i64,
}

impl AfterJob {
    fn from_work(work: &WorkItem) -> Self {
        Self {
            after: work.blueprint.after.clone(),
            token: work.token.clone(),
            children: work
                .children
                .iter()
                .map(|child| (child.destination.clone(), child.skipped))
                .collect(),
            delays_ms: work.blueprint.delays_ms.clone(),
            novel: work.novel.clone(),
            novel_id: work.blueprint.novel_id,
        }
    }
}

fn execute_after(
    job: AfterJob,
    overwrite: bool,
    encoder: Option<Arc<dyn DownloadFormatEncoder>>,
) -> Result<(), String> {
    if job.token.is_cancelled() {
        return Ok(());
    }
    match &job.after {
        AfterDownload::None => Ok(()),
        AfterDownload::EncodeEach { extension } => encode_each(&job, extension, encoder.as_deref()),
        AfterDownload::PackManga { format, archive_path, staging } => {
            let paths = job.children.iter().map(|(path, _)| path.clone()).collect();
            pixeval_media::manga::pack_manga_with_overwrite(paths, archive_path, *format, overwrite)
                .map_err(|err| err.to_string())?;
            if let Some(folder) = staging {
                cleanup_frames(&job, folder);
            }
            Ok(())
        }
        AfterDownload::SynthesizeUgoira { format, destination, folder } => {
            if *format == UgoiraFormat::Mp4 && !pixeval_media::ugoira::is_mp4_supported() {
                encode_ugoira(&job, "mp4", destination, folder, overwrite, encoder.as_deref())
            } else {
                synthesize(&job, *format, destination, folder, overwrite)
            }
        }
        AfterDownload::WriteDelayCsv { path } => write_delay_csv(&job.delays_ms, path),
        AfterDownload::SaveUgoiraZip { archive, metadata, frames } => super::ugoira_zip::finish(archive,metadata,frames,overwrite),
        AfterDownload::EncodeUgoira { extension, destination, folder } => {
            encode_ugoira(&job, extension, destination, folder, overwrite, encoder.as_deref())
        }
        AfterDownload::WriteNovel(output) => write_novel(&job, output, overwrite, encoder.as_deref()),
    }
}

fn encode_each(
    job: &AfterJob,
    extension: &str,
    encoder: Option<&dyn DownloadFormatEncoder>,
) -> Result<(), String> {
    for (path, skipped) in &job.children {
        if job.token.is_cancelled() {
            return Ok(());
        }
        if *skipped || !Path::new(path).is_file() {
            continue;
        }
        encode_output(job, path, true, |staged| {
            if let Some(codec) = codec_of(extension) {
                return pixeval_media::transcode::transcode_file(path, &staged, codec, None)
                    .map_err(|err| err.to_string());
            }
            let encoder = encoder.ok_or_else(|| format!("No encoder for .{extension}"))?;
            encoder_result(encoder.encode_static_image(path.clone(), staged, extension.to_owned()))
        })?;
    }
    Ok(())
}

fn encoder_result(message: String) -> Result<(), String> {
    if message.is_empty() { Ok(()) } else { Err(message) }
}

// Host encoders take a path and can infer the container from its filename.
// Give them an isolated sibling directory and publish only a complete file.
fn encode_output(job: &AfterJob, destination: &str, overwrite: bool,
    encode: impl FnOnce(String) -> Result<(), String>) -> Result<bool, String> {
    let path = Path::new(destination);
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let dir = tempfile::tempdir_in(parent).map_err(|e| e.to_string())?;
    let staged = dir.path().join(path.file_name().ok_or("Invalid encoder filename")?);
    let name = staged.to_str().ok_or("Invalid encoder output path")?;
    if job.token.is_cancelled() { return Ok(false); }
    encode(name.to_owned())?;
    if job.token.is_cancelled() { return Ok(false); }
    if !std::fs::symlink_metadata(&staged).is_ok_and(|m| m.is_file() && m.len() > 0) {
        return Err("Encoder did not create output or produced an empty file".into());
    }
    std::fs::OpenOptions::new().write(true).open(&staged)
        .and_then(|file| file.sync_all()).map_err(|e| e.to_string())?;
    if job.token.is_cancelled() { return Ok(false); }
    commit_file(name, destination, overwrite)?;
    Ok(true)
}

fn synthesize(job: &AfterJob, format: UgoiraFormat, destination: &str, folder: &str, overwrite: bool) -> Result<(), String> {
    if Path::new(destination).is_file() && !overwrite {
        cleanup_frames(job, folder);
        return Ok(());
    }
    let paths = job.children.iter().map(|(path, _)| path.clone()).collect();
    let delays = job.delays_ms.iter().copied().map(|delay| delay.max(1)).collect();
    if encode_output(job, destination, overwrite, |staged|
        pixeval_media::ugoira::synthesize_ugoira_from_frames(paths, &staged, format, delays)
            .map_err(|err| err.to_string()))? {
        cleanup_frames(job, folder);
    }
    Ok(())
}

fn encode_ugoira(
    job: &AfterJob,
    extension: &str,
    destination: &str,
    folder: &str,
    overwrite: bool,
    encoder: Option<&dyn DownloadFormatEncoder>,
) -> Result<(), String> {
    if Path::new(destination).is_file() && !overwrite {
        cleanup_frames(job, folder);
        return Ok(());
    }
    let Some(encoder) = encoder else {
        return Err(format!("No encoder for .{extension}"));
    };
    if ugoira_native_format(extension).is_some_and(|format| format != UgoiraFormat::Mp4 || pixeval_media::ugoira::is_mp4_supported()) {
        return Err(format!("Native ugoira format .{extension} was not synthesized"));
    }
    let paths = job.children.iter().map(|(path, _)| path.clone()).collect();
    let delays = job.delays_ms.iter().copied().map(|delay| delay.max(1)).collect();
    if encode_output(job, destination, overwrite, |staged|
        encoder_result(encoder.encode_animated(paths, delays, staged, extension.to_owned())))? {
        cleanup_frames(job, folder);
    }
    Ok(())
}

fn cleanup_frames(job: &AfterJob, folder: &str) {
    for (path, _) in &job.children {
        remove_path(path);
    }
    let _ = std::fs::remove_dir(folder);
}

fn write_delay_csv(delays: &[u32], path: &str) -> Result<(), String> {
    if let Some(parent) = Path::new(path).parent() {
        std::fs::create_dir_all(parent).map_err(|err| format!("Create directory error: {err}"))?;
    }
    let body = delays.iter().map(|delay| delay.to_string()).collect::<Vec<_>>().join(",");
    std::fs::write(path, body).map_err(|err| format!("Write error: {err}"))
}

fn write_novel(
    job: &AfterJob,
    output: &super::kinds::NovelOutput,
    overwrite: bool,
    encoder: Option<&dyn DownloadFormatEncoder>,
) -> Result<(), String> {
    if Path::new(&output.novel_file).is_file() && !overwrite {
        if output.delete_images_after {
            cleanup_frames(job, &output.image_folder);
        }
        return Ok(());
    }
    let novel = job.novel.as_deref().ok_or("Novel content is missing")?;
    let content = novel.content.as_ref().ok_or("Novel content is missing")?;
    if let Some(extension) = &output.extension {
        let Some(encoder) = encoder else {
            return Err(format!("No encoder for .{extension}"));
        };
        let paths = job.children.iter().map(|(path, _)| path.clone()).collect();
        let published = encode_output(job, &output.novel_file, overwrite, |staged|
            encoder_result(encoder.encode_novel(novel.text.clone(), paths, staged, extension.clone())))?;
        if published && output.delete_images_after {
            cleanup_frames(job, &output.image_folder);
        }
        return Ok(());
    }

    let built_in = output.built_in.unwrap_or(NovelBuiltIn::Txt);
    let bytes = match built_in {
        NovelBuiltIn::Txt => novel.text.as_bytes().to_vec(),
        NovelBuiltIn::Html => render_novel_html(job, content, &novel.title).into_bytes(),
        NovelBuiltIn::Markdown => render_novel_markdown(job, content).into_bytes(),
        NovelBuiltIn::Epub => render_novel_epub(job, content, novel)?,
    };
    super::transfer::write_output(Path::new(&output.novel_file), overwrite, |file| {
        std::io::Write::write_all(file, &bytes)
    })?;
    if output.delete_images_after {
        cleanup_frames(job, &output.image_folder);
    }
    Ok(())
}

fn render_novel_html(job: &AfterJob, content: &NovelContent, title: &str) -> String {
    let (images, illusts, cover) = novel_names(job, content);
    render_export_html_from_text(content.text.clone(), title.to_owned(), cover, images, illusts)
}

fn render_novel_markdown(job: &AfterJob, content: &NovelContent) -> String {
    let (images, illusts, cover) = novel_names(job, content);
    render_export_markdown_from_text(content.text.clone(), cover, images, illusts)
}

fn render_novel_epub(job: &AfterJob, content: &NovelContent, novel: &NovelAssets) -> Result<Vec<u8>, String> {
    let mut bytes = HashMap::new();
    for (path, _) in &job.children {
        if Path::new(path).is_file() {
            let data = std::fs::read(path).map_err(|e| format!("Read novel image error: {e}"))?;
            bytes.insert(file_name(path), data);
        }
    }
    for asset in super::kinds::novel_image_files(content, "") {
        if asset.url.starts_with("https://") || asset.url.starts_with("http://") {
            let name = file_name(&asset.destination);
            if bytes.get(&name).is_none_or(Vec::is_empty) {
                return Err(format!("Missing novel image: {name}"));
            }
        }
    }
    let cover = job.children.first().map(|(path, _)| file_name(path)).filter(|name| bytes.contains_key(name));
    let metadata = NovelEpubMetadataDto {
        id: job.novel_id,
        title: novel.title.clone(),
        author: novel.author.clone(),
        description: novel.caption.clone(),
        language: novel.language.clone(),
        cover_filename: cover,
    };
    build_epub_from_text(metadata, content.text.clone(), bytes).map_err(|err| err.to_string())
}

fn novel_names(
    job: &AfterJob,
    content: &NovelContent,
) -> (Vec<NovelImageRenderDto>, Vec<NovelIllustRenderDto>, Option<String>) {
    let mut names = job.children.iter().map(|(path, _)| file_name(path));
    let cover = names.next();
    let mut images = Vec::new();
    for image in &content.images {
        let filename = names.next().unwrap_or_default();
        images.push(NovelImageRenderDto {
            image_id: image.novel_image_id,
            url: filename.clone(),
            filename,
        });
    }
    let mut illusts = Vec::new();
    for illust in &content.illusts {
        let filename = names.next().unwrap_or_default();
        let web = format!("https://www.pixiv.net/artworks/{}", illust.id);
        illusts.push(NovelIllustRenderDto {
            illust_id: illust.id,
            page: illust.page,
            url: filename.clone(),
            app_uri: format!("pixeval://illust/{}", illust.id),
            web_uri: web,
            filename,
        });
    }
    (images, illusts, cover)
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

fn delete_final_output(work: &WorkItem) -> bool {
    match &work.blueprint.after {
        AfterDownload::WriteNovel(output) => remove_path(&output.novel_file),
        AfterDownload::PackManga { archive_path, .. } => remove_path(archive_path),
        AfterDownload::SynthesizeUgoira { destination, .. } | AfterDownload::EncodeUgoira { destination, .. } => {
            remove_path(destination)
        }
        AfterDownload::WriteDelayCsv { path } => remove_path(path),
        AfterDownload::SaveUgoiraZip { archive, metadata, .. } => super::ugoira_zip::remove_files(archive,metadata),
        AfterDownload::None | AfterDownload::EncodeEach { .. } => true,
    }
}

fn delete_local_work(work: &WorkItem) -> bool {
    if matches!(work.blueprint.after, AfterDownload::SaveUgoiraZip { .. }) { return delete_final_output(work); }
    let mut cleaned = true;
    for child in &work.children {
        cleaned &= remove_path(&child.destination);
    }
    cleaned &= delete_final_output(work);
    if let AfterDownload::PackManga { staging: Some(folder), .. } = &work.blueprint.after {
        // Remove only the empty staging directory after its known pages.
        if Path::new(folder).is_dir() {
            cleaned &= std::fs::remove_dir(folder).is_ok();
        }
    }
    if let AfterDownload::WriteNovel(output) = &work.blueprint.after {
        cleaned &= remove_path(&output.image_folder);
    }
    if let AfterDownload::SynthesizeUgoira { folder, .. } | AfterDownload::EncodeUgoira { folder, .. } = &work.blueprint.after {
        cleaned &= remove_path(folder);
    }
    if Path::new(&work.blueprint.open_destination).is_file() {
        cleaned &= remove_path(&work.blueprint.open_destination);
    }
    cleaned
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::DownloadPolicy;

    struct NovelEncoder { fail: bool, write: bool }
    impl DownloadFormatEncoder for NovelEncoder {
        fn encode_static_image(&self, _: String, _: String, _: String) -> String { unreachable!() }
        fn encode_animated(&self, _: Vec<String>, _: Vec<u32>, _: String, _: String) -> String { unreachable!() }
        fn encode_novel(&self, text: String, _: Vec<String>, destination: String, _: String) -> String {
            if self.write { std::fs::write(destination, text).unwrap(); }
            if self.fail { "fixture failure".into() } else { String::new() }
        }
    }

    #[test]
    fn staged_animation_survives_encoder_errors_and_cancellation_before_publish() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("动画.mp4");
        let name = dest.to_str().unwrap();
        let job = AfterJob {
            after: AfterDownload::None, token: CancellationToken::new(), children: vec![],
            delays_ms: vec![], novel: Default::default(), novel_id: 0,
        };
        std::fs::write(&dest, b"prior").unwrap();
        let interrupted = encode_output(&job, name, true, |path| {
            assert!(Path::new(&path).ends_with("动画.mp4"));
            std::fs::write(path, b"partial").unwrap();
            Err("encoding interrupted".into())
        });
        assert_eq!(interrupted.unwrap_err(), "encoding interrupted");
        assert_eq!(std::fs::read(&dest).unwrap(), b"prior");
        assert!(encode_output(&job, name, true, |path| {
            std::fs::write(path, []).unwrap();
            Ok(())
        }).is_err());
        assert!(encode_output(&job, name, true, |path| {
            std::fs::write(path, b"complete").unwrap();
            Ok(())
        }).unwrap());
        assert!(!encode_output(&job, name, true, |path| {
            std::fs::write(path, b"late").unwrap();
            job.token.cancel();
            Ok(())
        }).unwrap());
        assert_eq!(std::fs::read(&dest).unwrap(), b"complete");
        assert_eq!(dir.path().read_dir().unwrap().count(), 1);
    }

    #[test]
    fn host_mp4_policy_applies_to_enqueue_and_probes_and_survives_restore() {
        use pixeval_mako::{Illustration, IllustContentType};

        struct InterruptedMp4Encoder;
        impl DownloadFormatEncoder for InterruptedMp4Encoder {
            fn encode_static_image(&self, _: String, _: String, _: String) -> String { unreachable!() }
            fn encode_novel(&self, _: String, _: Vec<String>, _: String, _: String) -> String { unreachable!() }
            fn encode_animated(&self, paths: Vec<String>, delays: Vec<u32>, destination: String, extension: String) -> String {
                assert_eq!(delays, [40, 140]);
                assert_eq!(paths.len(), 2);
                assert!(Path::new(&paths[0]).ends_with("0.jpg"));
                assert!(Path::new(&paths[1]).ends_with("1.jpg"));
                assert!(Path::new(&destination).ends_with("42.mp4"));
                assert_eq!(extension, "mp4");
                "host conversion interrupted".into()
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_str().unwrap();
        let payload = serde_json::to_string(&Illustration {
            id: 42, illust_type: IllustContentType::Ugoira, ..Default::default()
        }).unwrap();
        let manager = DownloadManager::new(1, None, None);
        manager.set_download_policy(DownloadPolicy { ugoira_format: "Mp4".into(), ..Default::default() });
        let probe = || manager.plan_pixiv_probe(payload.clone(), false, -1, "@{id}.@{ext}".into(), root.into(), 0, String::new());
        let mp4 = dir.path().join("42.mp4");
        let native = pixeval_media::is_mp4_supported();
        assert_eq!(manager.supports_mp4_export(), native);
        assert_eq!(probe().probe_paths.iter().any(|path| Path::new(path) == mp4), native);

        manager.set_format_encoder(Some(Box::new(InterruptedMp4Encoder)));
        assert!(manager.supports_mp4_export());
        assert_eq!(probe().probe_paths.iter().map(Path::new).collect::<Vec<_>>(), [mp4.as_path()]);
        let destination = manager.enqueue_pixiv(payload.clone(), false, -1, "@{id}.@{ext}".into(), root.into(), 0, String::new());
        assert_eq!(Path::new(&manager.current_page_snapshot().ordinary_items[0].open_destination), mp4);
        manager.set_format_encoder(None);
        assert_eq!(manager.supports_mp4_export(), native);
        assert_eq!(probe().probe_paths.iter().any(|path| Path::new(path) == mp4), native);

        // At startup the queue can be read before the host attaches its callback.
        let storage = Arc::new(StorageEngine::new(":memory:".into()).unwrap());
        storage.download().add_or_replace_download_history(
            "42".into(), Some(pixeval_storage::ILLUSTRATION_SERIALIZE_KEY.into()), destination,
            state_code(DownloadState::Paused), Some("Mp4".into()), None, payload,
        ).unwrap();
        let reopened = DownloadManager::new(1, None, None);
        reopened.bind_storage(storage);
        reopened.restore_histories();
        let item = reopened.current_page_snapshot().ordinary_items.pop().unwrap();
        assert_eq!(item.state, DownloadState::Paused);
        assert_eq!(Path::new(&item.open_destination), mp4);
        if !native {
            reopened.set_format_encoder(Some(Box::new(InterruptedMp4Encoder)));
            let work = reopened.book.read().works[&item.key].clone();
            let mut job = AfterJob::from_work(&work);
            job.delays_ms = vec![40, 140];
            job.children = ["0.jpg", "1.jpg"].iter()
                .map(|name| (dir.path().join(name).to_string_lossy().into_owned(), false)).collect();
            let result = execute_after(job, true, reopened.encoder.read().clone());
            assert_eq!(result.unwrap_err(), "host conversion interrupted");
            assert!(!mp4.exists());
        }
    }

    #[test]
    fn extension_novel_export_commits_only_complete_successful_output() {
        let dir = tempfile::tempdir().unwrap();
        let output = super::super::kinds::novel_output_paths(
            &dir.path().join("novel.@{ext}").to_string_lossy(), "extension:fixture");
        let job = AfterJob {
            after: AfterDownload::None, token: CancellationToken::new(), children: vec![],
            delays_ms: vec![], novel_id: 1,
            novel: Some(Arc::new(NovelAssets { text: "complete".into(), content: Some(Default::default()), ..Default::default() })),
        };
        let temp = format!("{}.pixevaldownloading-file", output.novel_file);
        std::fs::write(&output.novel_file, "original").unwrap();
        assert!(write_novel(&job, &output, true, Some(&NovelEncoder { fail: true, write: true })).is_err());
        assert_eq!(std::fs::read_to_string(&output.novel_file).unwrap(), "original");
        assert!(!Path::new(&temp).exists());
        assert!(write_novel(&job, &output, true, Some(&NovelEncoder { fail: false, write: false })).unwrap_err().contains("did not create output"));
        assert_eq!(std::fs::read_to_string(&output.novel_file).unwrap(), "original");
        write_novel(&job, &output, true, Some(&NovelEncoder { fail: false, write: true })).unwrap();
        assert_eq!(std::fs::read_to_string(&output.novel_file).unwrap(), "complete");
        assert!(!Path::new(&temp).exists());
    }

    #[test]
    fn epub_output_can_embed_files_from_the_download_staging_directory() {
        use std::io::Read;
        let dir = tempfile::tempdir().unwrap();
        let output = super::super::kinds::novel_output_paths(
            &dir.path().join("有图.<ext>").to_string_lossy(), "Epub");
        std::fs::create_dir_all(&output.image_folder).unwrap();
        let asset = Path::new(&output.image_folder).join("42.png");
        // One complete 1 x 1 PNG.
        let image = b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90\x77\x53\xde\x00\x00\x00\x0c\x49\x44\x41\x54\x78\x9c\x63\x10\xd4\x8a\x04\x00\x00\xe4\x00\x95\x36\xc9\x1f\x6f\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\x82";
        std::fs::write(&asset, image).unwrap();
        let job = AfterJob {
            after: AfterDownload::None, token: CancellationToken::new(),
            children: vec![(Path::new(&output.image_folder).join("cover").display().to_string(), true),
                (asset.to_string_lossy().into_owned(), false)], delays_ms: vec![], novel_id: 42,
            novel: Some(Arc::new(NovelAssets {
                title: "星空".into(),
                content: Some(NovelContent {text: "[uploadimage:42]".into(),
                    images:vec![pixeval_mako::NovelImage {novel_image_id:42,
                        urls:pixeval_mako::NovelImageUrls { original:"https://i.pximg.net/42.png".into(), ..Default::default() },
                        ..Default::default()}], ..Default::default()}),
                ..Default::default()
            })),
        };
        std::fs::write(&output.novel_file, b"previous book").unwrap();
        std::fs::remove_file(&asset).unwrap();
        assert!(write_novel(&job, &output, true, None).unwrap_err().contains("42.png"));
        assert_eq!(std::fs::read(&output.novel_file).unwrap(), b"previous book");
        std::fs::write(&asset, image).unwrap();
        write_novel(&job, &output, true, None).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&output.novel_file).unwrap()).unwrap();
        let mut embedded = Vec::new();
        archive.by_name("OEBPS/images/42.png").unwrap().read_to_end(&mut embedded).unwrap();
        assert_eq!(embedded, image);
        assert!(!Path::new(&output.image_folder).exists());
    }

    fn request(path: &str, title: &str, artwork_id: &str, subscription_id: i64) -> ExternalImageRequest {
        let (serialize_key, payload_json) = serialize(&ArtworkPayload::Booru { post: pixeval_booru::BooruPost {
            id: artwork_id.to_string(), source: Some(title.to_string()), uploader_name: "Author".into(),
            original_url: "http://127.0.0.1:1/missing.jpg".into(), ..Default::default()
        }}).unwrap();
        ExternalImageRequest {
            artwork_id: artwork_id.to_string(),
            title: title.to_string(),
            author: "Author".to_string(),
            thumbnail_url: String::new(),
            website_uri: String::new(),
            app_uri: String::new(),
            original_url: "http://127.0.0.1:1/missing.jpg".to_string(),
            path_macro: path.to_string(),
            base_dir: String::new(),
            payload_json,
            serialize_key,
            work_subscription_id: subscription_id,
            subscription_type: if subscription_id == 0 { String::new() } else { "Bookmarks".to_string() },
            is_r18: false,
            is_r18g: false,
            create_date: "2020-01-01T00:00:00+00:00".to_string(),
        }
    }

    fn macro_file(dir: &std::path::Path, stem: &str) -> String {
        format!(
            "{}/{stem}.@{{ext}}",
            dir.to_string_lossy().replace('\\', "/")
        )
    }

    #[test]
    fn library_projection_matches_the_completed_queue_and_retained_folders() {
        let dir = tempfile::tempdir().unwrap();
        let manager = DownloadManager::new(1, None, None);
        let template = plan_external(
            &request(&macro_file(dir.path(), "fixture"), "item", "1", 0),
            &DownloadPolicy::default(),
        )
        .unwrap();
        for (rank, subscription) in [6, 9, 5, 0, 9, 2, 0, 6, 0].into_iter().enumerate() {
            let mut plan = template.clone();
            plan.title = rank.to_string();
            if rank == 1 {
                plan.after = AfterDownload::SaveUgoiraZip {
                    archive: "animation.zip".into(),
                    metadata: "timing".into(),
                    frames: Vec::new(),
                };
            }
            let key = work_key(&format!("work-{rank}"), &plan.artwork_id, subscription);
            let mut item = WorkItem::fresh(key.clone(), plan, subscription);
            item.state = DownloadState::Completed;
            if rank == 8 {
                item.initialized = true;
                item.children[0].state = DownloadState::Error;
                item.children[0].error = Some("failed transfer".into());
            }
            let mut book = manager.book.write();
            book.order.push(key.clone());
            book.works.insert(key, item);
        }
        let ids = [9, 5, 9];
        let folders = ids.map(|subscription_id| DownloadFolderMeta {
            subscription_id,
            display_name: String::new(),
            avatar_url: String::new(),
            subscription_type: 0,
            work_kind: 0,
        });
        let page = manager.snapshot_with_retained_folders(&folders);
        let expected: Vec<_> = page
            .ordinary_items
            .into_iter()
            .chain(page.folders.into_iter().flat_map(|f| f.items))
            .filter(|i| i.state == DownloadState::Completed)
            .map(|i| {
                (
                    i.open_destination,
                    i.title,
                    i.author,
                    manager.is_ugoira_zip(&i.key),
                )
            })
            .collect();
        let outputs = manager
            .completed_outputs(
                ids.into_iter().inspect(|_| {
                    assert!(manager.book.try_write().is_some());
                }),
                || false,
            )
            .unwrap();
        let actual: Vec<_> = outputs
            .into_iter()
            .map(|i| (i.open_destination, i.title, i.author, i.ugoira_zip))
            .collect();
        assert_eq!(actual, expected);
        assert_eq!(
            actual.iter().map(|i| i.1.as_str()).collect::<Vec<_>>(),
            ["3", "6", "1", "4", "2", "5", "0", "7"]
        );
        let visited = std::cell::Cell::new(0);
        assert!(
            manager
                .completed_outputs(ids, || {
                    visited.set(visited.get() + 1);
                    visited.get() == 4
                })
                .is_none()
        );
        assert_eq!(visited.get(), 4);
    }

    #[test]
    fn mobile_booru_rejects_restricted_media_and_outside_destinations_before_enqueue() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("downloads").display().to_string();
        let manager = DownloadManager::new(1, None, None);
        let mut post = pixeval_booru::BooruPost {
            id: "42".into(), original_url:"https://example.test/original.webp".into(),
            is_deleted:true, ..Default::default()
        };
        assert!(manager.enqueue_mobile_booru(post.clone(), "@{id}.@{ext}".into(), base.clone()).is_err());
        post.is_deleted = false;
        assert!(manager.enqueue_mobile_booru(post, macro_file(dir.path(),"outside"), base).is_err());
        assert!(manager.current_page_snapshot().ordinary_items.is_empty());
    }

    fn wait_completed(manager: &DownloadManager, count: usize) -> DownloadPageSnapshot {
        let start = std::time::Instant::now();
        loop {
            let snapshot = manager.current_page_snapshot();
            let done = snapshot.ordinary_items.iter().filter(|item| item.state == DownloadState::Completed).count()
                + snapshot
                    .folders
                    .iter()
                    .flat_map(|folder| folder.items.iter())
                    .filter(|item| item.state == DownloadState::Completed)
                    .count();
            if done >= count || start.elapsed() > std::time::Duration::from_secs(5) {
                return snapshot;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    #[test]
    fn existing_file_is_skipped_without_network() {
        let manager = DownloadManager::new(2, None, None);
        manager.set_download_policy(DownloadPolicy {
            overwrite: false,
            ..DownloadPolicy::default()
        });
        let dir = tempfile::tempdir().unwrap();
        let macro_path = macro_file(dir.path(), "pic");
        let planned = plan_external(&request(&macro_path, "One", "9", 0), &DownloadPolicy::default()).unwrap();
        std::fs::write(&planned.files[0].destination, b"already").unwrap();
        manager.enqueue_external_image(request(&macro_path, "One", "9", 0));
        let snapshot = wait_completed(&manager, 1);
        assert_eq!(snapshot.ordinary_items.len(), 1);
        assert_eq!(snapshot.ordinary_items[0].state, DownloadState::Completed);
        assert_eq!(std::fs::read(&planned.files[0].destination).unwrap(), b"already");
    }

    #[test]
    fn same_key_replaces_and_moves_to_front() {
        let manager = DownloadManager::new(1, None, None);
        manager.set_download_policy(DownloadPolicy { overwrite: false, ..DownloadPolicy::default() });
        let dir = tempfile::tempdir().unwrap();
        let first = macro_file(dir.path(), "a");
        let second = macro_file(dir.path(), "b");
        for (path, title, id) in [(&first, "First", "1"), (&second, "Second", "2")] {
            let planned = plan_external(&request(path, title, id, 0), &DownloadPolicy::default()).unwrap();
            std::fs::write(&planned.files[0].destination, b"x").unwrap();
            manager.enqueue_external_image(request(path, title, id, 0));
        }
        manager.enqueue_external_image(request(&first, "Replaced", "1", 0));
        let snapshot = wait_completed(&manager, 2);
        assert_eq!(snapshot.ordinary_items.len(), 2);
        assert_eq!(snapshot.ordinary_items[0].title, "Replaced");
        assert_eq!(snapshot.ordinary_items[0].artwork_id, "1");
    }

    #[test]
    fn subscription_and_ordinary_keys_stay_separate() {
        let manager = DownloadManager::new(2, None, None);
        manager.set_download_policy(DownloadPolicy { overwrite: false, ..DownloadPolicy::default() });
        manager.set_subscriptions(vec![DownloadFolderMeta {
            subscription_id: 5,
            display_name: "Folder".to_string(),
            avatar_url: String::new(),
            subscription_type: 0,
            work_kind: 0,
        }]);
        let dir = tempfile::tempdir().unwrap();
        let path = macro_file(dir.path(), "shared");
        let planned = plan_external(&request(&path, "Ordinary", "3", 0), &DownloadPolicy::default()).unwrap();
        std::fs::write(&planned.files[0].destination, b"x").unwrap();
        manager.enqueue_external_image(request(&path, "Ordinary", "3", 0));
        manager.enqueue_external_image(request(&path, "Subscribed", "3", 5));
        let snapshot = wait_completed(&manager, 2);
        assert_eq!(snapshot.ordinary_items.len(), 1);
        assert_eq!(snapshot.folders.len(), 1);
        assert_eq!(snapshot.folders[0].items.len(), 1);
        assert_eq!(snapshot.folders[0].items[0].title, "Subscribed");
        assert_eq!(snapshot.folders[0].current_state, DownloadState::Completed);
        assert_eq!(snapshot.folders[0].completed_count, 1);
    }

    #[test]
    fn timed_out_child_does_not_finish_a_work_or_folder_with_live_transfers() {
        let dir = tempfile::tempdir().unwrap();
        let blueprint = plan_external(&request(&macro_file(dir.path(), "page"), "Sample", "3", 0),
                                      &DownloadPolicy::default()).unwrap();
        let key = work_key(&blueprint.destination, &blueprint.artwork_id, 0);
        let mut work = WorkItem::fresh(key, blueprint, 0);
        work.initialized = true;
        let companion = work.children[0].clone();
        work.children[0].state = DownloadState::Error;
        work.children[0].error = Some("request timed out".into());
        work.children.push(companion);
        for state in [DownloadState::Queued, DownloadState::Running, DownloadState::Pending] {
            work.children[1].state = state;
            assert_eq!(work.presentation().0, state);
            assert_eq!(work.presentation().4, 1);
            assert!(work.needs_execution());
        }
        work.children[1].state = DownloadState::Completed;
        assert_eq!(work.presentation().0, DownloadState::Error);
        assert!(!work.needs_execution());
        let mut book = crate::plan::book::WorkBook::default();
        book.order.push(work.key.clone());
        book.works.insert(work.key.clone(), work);
        let failed = book.snapshot().ordinary_items.remove(0);
        let mut sibling = failed.clone();
        sibling.error_count = 0;
        for state in [DownloadState::Queued, DownloadState::Running, DownloadState::Pending, DownloadState::Completed] {
            sibling.state = state;
            let (group, _, _, _, errors) = crate::plan::snapshot::aggregate_items(&[failed.clone(), sibling.clone()]);
            assert_eq!(group, if state == DownloadState::Completed { DownloadState::Error } else { state });
            assert_eq!(errors, 1);
        }
    }

    #[test]
    fn completed_children_still_need_execution_until_the_final_output_is_ready() {
        let dir = tempfile::tempdir().unwrap();
        let blueprint = plan_external(&request(&macro_file(dir.path(), "page"), "Sample", "3", 0),
                                      &DownloadPolicy::default()).unwrap();
        let key = work_key(&blueprint.destination, &blueprint.artwork_id, 0);
        let mut work = WorkItem::fresh(key, blueprint, 0);
        work.initialized = true;
        work.state = DownloadState::Running;
        for child in &mut work.children {
            child.state = DownloadState::Completed;
        }
        assert_eq!(work.presentation().0, DownloadState::Pending);
        assert!(work.needs_execution());
        work.state = DownloadState::Completed;
        assert_eq!(work.presentation().0, DownloadState::Completed);
        assert!(!work.needs_execution());
    }

    #[test]
    fn clearing_work_history_keeps_outputs_and_rejects_prior_workers_after_reenqueue() {
        let storage = Arc::new(StorageEngine::new(":memory:".into()).unwrap());
        let manager = DownloadManager::new(1, None, None);
        manager.bind_storage(storage.clone());
        let dir = tempfile::tempdir().unwrap();
        let policy = DownloadPolicy::default();
        let template = macro_file(dir.path(), "shared");
        let ordinary = plan_external(&request(&template, "Ordinary", "3", 0), &policy).unwrap();
        let subscribed = plan_external(&request(&template, "Subscribed", "3", 5), &policy).unwrap();
        let path = ordinary.files[0].destination.clone();
        std::fs::write(&path, b"saved").unwrap();
        let key = work_key(&ordinary.destination, &ordinary.artwork_id, 0);
        manager.install(ordinary.clone(), 0, false);
        manager.install(subscribed, 5, false);
        let previous = Persist::from_work(&manager.book.read().works[&key]);
        let token = manager.book.read().works[&key].token.clone();
        manager.clear_work_history().unwrap();
        assert!(token.is_cancelled());
        assert!(manager.book.read().works.is_empty());
        assert_eq!(storage.download().count_download_history().unwrap(), 0);
        assert_eq!(storage.download().count_subscription_download_history().unwrap(), 0);
        assert_eq!(std::fs::read(&path).unwrap(), b"saved");

        manager.install(ordinary, 0, false);
        assert!(!manager.is_running(&key, previous.generation));
        manager.persist_state(&Persist { state: DownloadState::Error, ..previous });
        let persisted = load_history(&storage);
        assert_eq!(persisted.len(), 1);
        assert_eq!(state_from_code(persisted[0].state), DownloadState::Queued);
    }

    #[test]
    fn unknown_history_payload_is_not_guessed_or_deleted() {
        let storage = Arc::new(StorageEngine::new(":memory:".into()).unwrap());
        storage.download().add_or_replace_download_history("42".into(), Some("UnknownNovel".into()),
            "invalid.jpg".into(), state_code(DownloadState::Queued), None, None, "{\"id\":42}".into()).unwrap();
        let manager = DownloadManager::new(1, None, None);
        manager.bind_storage(storage.clone());
        manager.restore_histories();
        let snapshot = manager.current_page_snapshot();
        assert_eq!(snapshot.ordinary_items[0].state, DownloadState::Error);
        assert!(snapshot.ordinary_items[0].error_message.is_some());
        assert_eq!(storage.download().count_download_history().unwrap(), 1);
    }

    #[test]
    fn restored_manga_packs_staged_pages_and_preserves_older_loose_downloads() {
        use pixeval_mako::{ImageUrls, MetaPage};
        let dir = tempfile::tempdir().unwrap();
        let storage = Arc::new(StorageEngine::new(":memory:".into()).unwrap());
        let manager = DownloadManager::new(1, None, None);
        manager.bind_storage(storage.clone());
        manager.set_overwrite(false);
        let policy = DownloadPolicy { illustration_format: "Cbz".into(), ..Default::default() };
        for (id, state) in [(42, DownloadState::Pending), (43, DownloadState::Completed)] {
            let illustration = Illustration {
                id, page_count: 2,
                meta_pages: (0..2).map(|n| MetaPage {
                    image_urls: ImageUrls { original: Some(format!("https://i.pximg.net/{id}_p{n}.jpg")), ..Default::default() },
                }).collect(),
                ..Default::default()
            };
            let json = serde_json::to_string(&illustration).unwrap();
            let policy_for_files = if id == 42 { policy.clone() } else { DownloadPolicy::default() };
            let plan = plan_pixiv(&json, false, -1, "@{id}@{is_pic_set?p@{pic_set_index}:}.@{ext}",
                dir.path().to_str().unwrap(), 0, "", &policy_for_files).unwrap();
            for (index, page) in plan.files.iter().enumerate() {
                std::fs::create_dir_all(Path::new(&page.destination).parent().unwrap()).unwrap();
                std::fs::write(&page.destination, format!("page {index}")).unwrap();
            }
            storage.download().add_or_replace_download_history(id.to_string(), Some(plan.serialize_key),
                plan.destination, state_code(state), Some("Cbz".into()), None, json).unwrap();
        }
        manager.restore_histories();
        let snapshot = wait_completed(&manager, 2);
        let packed = snapshot.ordinary_items.iter().find(|item| item.artwork_id == "42").unwrap();
        let loose = snapshot.ordinary_items.iter().find(|item| item.artwork_id == "43").unwrap();
        assert_eq!(Path::new(&packed.open_destination), dir.path().join("42.cbz"));
        assert!(std::fs::read(&packed.open_destination).unwrap().starts_with(b"PK"));
        assert!(!dir.path().join("42.cbz.pages.pixevaldownloading").exists());
        assert_eq!(Path::new(&loose.open_destination), dir.path());
        assert_eq!(std::fs::read(dir.path().join("43p1.jpg")).unwrap(), b"page 1");
    }

    #[test]
    fn restore_requeues_interrupted_transfers_and_post_processing() {
        let directory = tempfile::tempdir().unwrap();
        let storage = Arc::new(StorageEngine::new(":memory:".into()).unwrap());
        let manager = DownloadManager::new(1, None, None);
        manager.bind_storage(storage.clone());
        manager.set_overwrite(false);
        for (id, state) in [("1", DownloadState::Running), ("2", DownloadState::Pending)] {
            let request = request(&macro_file(directory.path(), id), "Interrupted", id, 0);
            let plan = plan_external(&request, &DownloadPolicy::default()).unwrap();
            std::fs::write(&plan.files[0].destination, b"page").unwrap();
            storage.download().add_or_replace_download_history(
                id.into(), Some(plan.serialize_key), plan.destination, state_code(state),
                Some(plan.format_token), None, plan.payload_json,
            ).unwrap();
        }
        manager.restore_histories();
        let snapshot = wait_completed(&manager, 2);
        assert_eq!(snapshot.ordinary_items.len(), 2);
        assert!(snapshot.ordinary_items.iter().all(|item| item.state == DownloadState::Completed));
        assert_eq!(manager.ongoing_work_count(), 0);
    }

    #[test]
    fn history_restore_does_not_restart_completed_work() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Arc::new(StorageEngine::new(":memory:".to_string()).unwrap());
        let manager = DownloadManager::new(1, None, None);
        manager.bind_storage(storage.clone());
        manager.set_download_policy(DownloadPolicy { overwrite: false, ..DownloadPolicy::default() });
        let path = macro_file(dir.path(), "kept");
        let planned = plan_external(&request(&path, "Kept", "8", 0), &DownloadPolicy::default()).unwrap();
        std::fs::write(&planned.files[0].destination, b"kept").unwrap();
        let destination = manager.enqueue_external_image(request(&path, "Kept", "8", 0));
        let snapshot = wait_completed(&manager, 1);
        assert_eq!(snapshot.ordinary_items[0].state, DownloadState::Completed);
        let row = storage.download().get_download_history_by_destination(destination.clone()).unwrap().unwrap();
        assert_eq!(row.state, state_code(DownloadState::Completed));

        let restored = DownloadManager::new(1, None, None);
        restored.bind_storage(storage);
        restored.set_download_policy(DownloadPolicy { overwrite: false, ..DownloadPolicy::default() });
        restored.restore_histories();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let snapshot = restored.current_page_snapshot();
        assert_eq!(snapshot.ordinary_items.len(), 1);
        assert_eq!(snapshot.ordinary_items[0].state, DownloadState::Completed);
        assert_eq!(snapshot.ordinary_items[0].title, "Kept");
        assert_eq!(std::fs::read(&planned.files[0].destination).unwrap(), b"kept");
    }
}
