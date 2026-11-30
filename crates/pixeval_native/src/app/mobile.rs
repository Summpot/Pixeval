//! An explicitly owned mobile session. It never opens the legacy APP_STATE's
//! temporary database or shares the Avalonia desktop profile.
pub use super::mobile_preferences::MobilePreferences;
pub use pixeval_maho::system_proxy::{register_system_proxy, has_system_proxy_selector};
mod credentials;
pub use credentials::MobileCredentials;
use parking_lot::Mutex;
use pixeval_cache::ImageCache;
use pixeval_download::{DownloadManager, DownloadNetworkOptions};
use pixeval_mako::{MakoClient, MakoSessionCallback, WorkEntry};
use pixeval_storage::StorageEngine;
use pixeval_subscription::{SubscriptionSync, SubscriptionSyncConfig};
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Once, Weak};

use super::api::events::SessionEvent;
use super::events::{EventHub, SessionEventReceiver};

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileDirectories {
    pub data: String,
    pub cache: String,
    pub downloads: String,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct MobileCapabilities {
    pub dynamic_dotnet_plugins: bool,
    pub desktop_updater: bool,
    pub mp4_export: bool,
}

struct SessionCallback {
    credentials: Arc<dyn MobileCredentials>,
    events: EventHub<SessionEvent>,
}
impl MakoSessionCallback for SessionCallback {
    fn on_auth_invalidated(&self, reason: String) {
        let _ = self.credentials.invalidate();
        let _ = self.events.send(SessionEvent::AuthInvalidated { reason });
    }
    fn on_rate_limit_encountered(&self, retry_after_seconds: u64) {
        let _ = self.events.send(SessionEvent::RateLimited {
            retry_after_seconds,
        });
    }
}

static ACTIVE: LazyLock<Mutex<Weak<MobileRuntime>>> = LazyLock::new(Default::default);

#[derive(uniffi::Object)]
pub struct MobileRuntime {
    external_credentials: Option<Weak<dyn MobileCredentials>>,
    directories: MobileDirectories,
    client: Arc<MakoClient>,
    storage: Arc<StorageEngine>,
    cache: Arc<ImageCache>,
    downloads: Arc<DownloadManager>,
    restored_downloads: Once,
    events: EventHub<SessionEvent>,
    preferences: Mutex<MobilePreferences>,
    subscriptions: Arc<SubscriptionSync>,
}

#[uniffi::export]
impl MobileRuntime {
    /// Call on a worker thread. An existing runtime may only be reopened for
    /// exactly the same profile; live native owners cannot be replaced.
    #[uniffi::constructor]
    pub fn open(directories: MobileDirectories) -> Result<Arc<Self>, String> {
        Self::open_profile(directories, None)
    }

    pub fn directories(&self) -> MobileDirectories {
        self.directories.clone()
    }
    pub fn client(&self) -> Arc<MakoClient> {
        self.client.clone()
    }
    pub fn storage(&self) -> Arc<StorageEngine> {
        self.storage.clone()
    }
    pub fn cache(&self) -> Arc<ImageCache> {
        self.cache.clone()
    }
    pub fn downloads(&self) -> Arc<DownloadManager> {
        self.downloads.clone()
    }
    pub fn subscriptions(&self) -> Arc<SubscriptionSync> {
        self.subscriptions.clone()
    }
    pub fn subscription_owner_id(&self) -> Option<i64> {
        match &self.external_credentials {
            Some(binding) => binding.upgrade()?.account_id(),
            None => self.client.get_user()?.id.parse().ok(),
        }
    }
    pub fn download_snapshot_with_subscriptions(&self) -> Result<pixeval_download::plan::DownloadPageSnapshot, String> {
        let records = self.storage.get_all_subscriptions().map_err(|e|e.to_string())?;
        let folders: Vec<_> = records.into_iter().map(|sub|pixeval_download::plan::DownloadFolderMeta {
            subscription_id:sub.history_entry_id, display_name:sub.title, avatar_url:sub.avatar,
            subscription_type:sub.subscription_type, work_kind:sub.work_kind,
        }).collect();
        Ok(self.downloads.snapshot_with_retained_folders(&folders))
    }
    pub fn preferences(&self) -> MobilePreferences {
        self.preferences.lock().clone()
    }
    pub fn update_preferences(&self, preferences: MobilePreferences) -> Result<(), String> {
        self.commit_preferences(preferences, &mut self.preferences.lock())
    }
    pub fn record_browse(&self, work: WorkEntry) -> Result<(), String> {
        let payload = pixeval_storage::payload::ArtworkPayload::Work { entry: work };
        let (key, json) =
            pixeval_storage::payload::serialize(&payload).map_err(|e| e.to_string())?;
        self.storage
            .history()
            .add_or_replace_browse_history(
                pixeval_storage::payload::artwork_id(&payload),
                Some(key),
                pixeval_storage::payload::work_key(&payload),
                json,
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    pub fn help_document(&self, topic: Option<String>) -> String {
        help::document(&self.preferences.lock().language, topic.as_deref()).into()
    }

    pub fn session_events(&self) -> SessionEventReceiver {
        SessionEventReceiver::from_hub(&self.events)
    }
    pub fn capabilities(&self) -> MobileCapabilities {
        MobileCapabilities {
            dynamic_dotnet_plugins: false,
            desktop_updater: false,
            mp4_export: self.downloads.supports_mp4_export(),
        }
    }

    /// Checkpoint work before suspension. Owners must still cancel their feeds
    /// and join callback collectors before releasing their generated handles.
    pub fn suspend(&self) {
        self.subscriptions.stop_daemon();
        self.subscriptions.cancel_all();
        for task in self.downloads.current_page_snapshot().ordinary_items {
            self.downloads.pause_work(task.key);
        }
        for folder in self.downloads.current_page_snapshot().folders {
            for task in folder.items {
                self.downloads.pause_work(task.key);
            }
        }
    }
}

impl MobileRuntime {
    pub fn localized_help(&self, language: &str, topic: &str) -> &'static str {
        help::document(language, Some(topic))
    }

    /// Opens a profile with a credential sink bound to that account. The
    /// legacy constructor continues using its own database-backed sink.
    pub fn open_profile(
        directories: MobileDirectories,
        credentials: Option<Arc<dyn MobileCredentials>>,
    ) -> Result<Arc<Self>, String> {
        let runtime = Self::prepare_profile(directories, credentials)?;
        runtime.restore_downloads();
        Ok(runtime)
    }

    pub fn restore_downloads(&self) {
        self.restored_downloads.call_once(|| self.downloads.restore_histories());
    }

    /// Background discovery can create new subscription tasks. Saved user
    /// transfers resume when the foreground adopts this same runtime.
    pub fn prepare_profile(
        directories: MobileDirectories,
        credentials: Option<Arc<dyn MobileCredentials>>,
    ) -> Result<Arc<Self>, String> {
        let directories = normalize_directories(directories)?;
        let external_credentials = credentials.as_ref().map(Arc::downgrade);
        let owner_id = credentials.as_ref().and_then(|binding| binding.account_id());
        let mut active = ACTIVE.lock();
        if let Some(runtime) = active.upgrade() {
            let same_sink = match (&runtime.external_credentials, &external_credentials) {
                (None, None) => true,
                (Some(previous), Some(requested)) => previous.ptr_eq(requested),
                _ => false,
            };
            return if runtime.directories == directories && same_sink {
                Ok(runtime)
            } else {
                Err("A mobile runtime is already open for another profile".into())
            };
        }
        let storage = Arc::new(
            StorageEngine::new(
                PathBuf::from(&directories.data)
                    .join("pixeval.db")
                    .to_string_lossy()
                    .into_owned(),
            )
            .map_err(|e| e.to_string())?,
        );
        let preferences_path = PathBuf::from(&directories.data).join("mobile.json");
        let preferences: MobilePreferences = if preferences_path.exists() {
            serde_json::from_slice(&std::fs::read(&preferences_path).map_err(|e| e.to_string())?)
                .map_err(|e| format!("Invalid mobile preferences: {e}"))?
        } else {
            MobilePreferences::default()
        };
        preferences.validate()?;
        // Older mobile profiles accepted free-form values. Keep the original
        // preference editable even if it cannot be used as an image host.
        let mirror = preferences.image_mirror().ok().flatten();
        let config = preferences.configuration();
        let client = MakoClient::new(config.clone()).map_err(|e| e.to_string())?;
        let events = EventHub::new(256);
        let credentials = credentials.unwrap_or_else(|| storage.clone());
        client.set_session_callback(Some(Box::new(SessionCallback {
            credentials: credentials.clone(),
            events: events.clone(),
        })));
        client.set_token_persistence(Some(Arc::new(move |response| credentials.store(response))));
        let capacity = u64::from(preferences.image_cache_limit_mib) << 20;
        let cache = ImageCache::new(directories.cache.clone(), Some(capacity))
            .map_err(|e| e.to_string())?;
        cache.update_network_options(
            config.domain_fronting_enabled,
            config.split_delay_ms,
            config.host_ips.clone(),
            config.proxy_url.clone(),
        );
        let downloads = DownloadManager::new(
            preferences.download_concurrency,
            None,
            Some(DownloadNetworkOptions {
                proxy_url: config.proxy_url,
                static_domain_ips: if config.domain_fronting_enabled { config.host_ips } else { Default::default() },
            }),
        );
        cache.set_image_mirror(mirror.clone());
        downloads.set_image_mirror(mirror);
        downloads.bind_storage(storage.clone());
        downloads.bind_mako(client.clone());
        downloads.set_download_policy(pixeval_download::plan::DownloadPolicy {
            overwrite: preferences.overwrite,
            illustration_format: preferences.illustration_format.clone(),
            ugoira_format: preferences.ugoira_format.clone(),
            novel_format: preferences.novel_format.clone(),
        });
        let subscriptions = Arc::new(SubscriptionSync::new_with_services(
            storage.clone(),
            client.clone(),
            downloads.clone(),
            SubscriptionSyncConfig {
                download_path_macro: preferences.download_path_macro.clone(),
                base_download_dir: directories.downloads.clone(),
                overwrite: preferences.overwrite,
                duplicate_stop_threshold: 5,
                my_user_id: owner_id,
            },
            None,
        ));
        let runtime = Arc::new(Self {
            external_credentials,
            directories,
            client,
            storage,
            cache,
            downloads,
            restored_downloads: Once::new(),
            events,
            preferences: Mutex::new(preferences),
            subscriptions,
        });
        *active = Arc::downgrade(&runtime);
        Ok(runtime)
    }

    /// Checks a new login without installing its token in the current session.
    pub async fn verify_refresh_token(
        &self,
        token: String,
    ) -> Result<pixeval_mako::TokenResponse, String> {
        let config = self.preferences.lock().configuration();
        let client = MakoClient::new(config).map_err(|_| "无法创建认证客户端")?;
        client.set_refresh_token(token);
        client.refresh_token().await.map_err(|error| match error {
            pixeval_mako::MakoError::Network { .. } => "网络连接失败，请稍后重试".to_string(),
            _ => "无法验证 Refresh Token，请重新登录".to_string(),
        })
    }

    /// Exchanges this login's verifier without modifying the active profile.
    pub async fn verify_authorization_code(
        &self,
        code: String,
        verifier: String,
    ) -> Result<pixeval_mako::TokenResponse, String> {
        let config = self.preferences.lock().configuration();
        let client = MakoClient::new(config).map_err(|_| "无法创建认证客户端")?;
        client
            .exchange_code(code, verifier)
            .await
            .map_err(|error| match error {
                pixeval_mako::MakoError::Network { .. } => "网络连接失败，请重新开始登录".into(),
                _ => "授权码交换失败，请重新开始登录".into(),
            })
    }

    /// Changes only the named fields under the same lock as full preference updates.
    pub fn edit_preferences(
        &self,
        edit: impl FnOnce(&mut MobilePreferences),
    ) -> Result<(), String> {
        self.try_edit_preferences(|prefs| {
            edit(prefs);
            Ok(())
        })
    }

    /// Verifies a pending edit against the same snapshot that will be committed.
    pub fn try_edit_preferences(
        &self,
        edit: impl FnOnce(&mut MobilePreferences) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut previous = self.preferences.lock();
        let mut next = previous.clone();
        edit(&mut next)?;
        self.commit_preferences(next, &mut previous)
    }

    fn commit_preferences(
        &self,
        preferences: MobilePreferences,
        previous: &mut MobilePreferences,
    ) -> Result<(), String> {
        preferences.validate()?;
        let parsed = preferences.image_mirror();
        let mirror = if preferences.mirror_host == previous.mirror_host { parsed.ok().flatten() } else { parsed? };
        self.client
            .update_configuration(preferences.configuration())
            .map_err(|e| e.to_string())?;
        let target = PathBuf::from(&self.directories.data).join("mobile.json");
        let temp = target.with_extension("json.tmp");
        let result = serde_json::to_vec_pretty(&preferences)
            .map_err(|e| e.to_string())
            .and_then(|data| std::fs::write(&temp, data).map_err(|e| e.to_string()))
            .and_then(|_| std::fs::rename(&temp, &target).map_err(|e| e.to_string()));
        if let Err(error) = result {
            let _ = self.client.update_configuration(previous.configuration());
            return Err(error);
        }
        let network = preferences.configuration();
        self.cache.update_network_options(
            network.domain_fronting_enabled,
            network.split_delay_ms,
            network.host_ips.clone(),
            network.proxy_url.clone(),
        );
        self.cache.set_image_mirror(mirror.clone());
        self.downloads.set_image_mirror(mirror);
        self.downloads.set_concurrency(preferences.download_concurrency);
        self.downloads
            .update_network_options(Some(DownloadNetworkOptions {
                proxy_url: network.proxy_url,
                static_domain_ips: if network.domain_fronting_enabled { network.host_ips } else { Default::default() },
            }));
        self.downloads
            .set_download_policy(pixeval_download::plan::DownloadPolicy {
                overwrite: preferences.overwrite,
                illustration_format: preferences.illustration_format.clone(),
                ugoira_format: preferences.ugoira_format.clone(),
                novel_format: preferences.novel_format.clone(),
            });
        self.subscriptions.update_config(SubscriptionSyncConfig {
            download_path_macro: preferences.download_path_macro.clone(),
            base_download_dir: self.directories.downloads.clone(),
            overwrite: preferences.overwrite,
            duplicate_stop_threshold: 5,
            my_user_id: self.subscription_owner_id(),
        });
        self.subscriptions
            .set_daemon_interval(preferences.subscription_interval_seconds);
        *previous = preferences;
        Ok(())
    }
}

impl Drop for MobileRuntime {
    fn drop(&mut self) {
        self.suspend();
        self.client.set_session_callback(None);
        self.client.set_token_persistence(None);
        self.client.set_profile_cookie(None);
        self.downloads.set_page_callback(None);
        self.downloads.set_format_encoder(None);
        self.cache.close();
    }
}

fn normalize_directories(directories: MobileDirectories) -> Result<MobileDirectories, String> {
    fn normalize(value: String) -> Result<String, String> {
        let path = PathBuf::from(&value);
        if value.trim().is_empty() || !path.is_absolute() {
            return Err("Mobile directories must be nonempty absolute paths".into());
        }
        std::fs::create_dir_all(&path).map_err(|e| format!("Cannot create {value}: {e}"))?;
        Ok(path
            .canonicalize()
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .into_owned())
    }
    Ok(MobileDirectories {
        data: normalize(directories.data)?,
        cache: normalize(directories.cache)?,
        downloads: normalize(directories.downloads)?,
    })
}

#[uniffi::export]
pub fn mobile_oauth_code(url: String) -> Option<String> {
    let uri = url::Url::parse(&url).ok()?;
    let valid =
        (uri.scheme() == "pixiv" && uri.host_str() == Some("account") && uri.path() == "/login")
            || (uri.scheme() == "https"
                && uri.host_str() == Some("app-api.pixiv.net")
                && uri.path() == "/web/v1/users/auth/pixiv/callback");
    if !valid
        || !uri.username().is_empty()
        || uri.password().is_some()
        || uri.port().is_some()
        || uri.fragment().is_some()
    {
        return None;
    }
    let mut codes = uri
        .query_pairs()
        .filter(|(key, _)| key == "code")
        .map(|(_, value)| value);
    let code = codes.next()?;
    if code.is_empty() || codes.next().is_some() {
        return None;
    }
    Some(code.into_owned())
}

/// A deterministic FFI diagnostic using the actual application callback types.
/// Nothing is registered globally and every worker is joined before returning.
#[derive(Debug, uniffi::Record)]
pub struct MobileCallbackReport {
    pub tag_names: Vec<String>,
    pub author_names: Vec<String>,
    pub encoder_result: String,
    pub completed_workers: u32,
}

#[uniffi::export(async_runtime = "tokio")]
pub async fn verify_mobile_callbacks(
    storage: Box<dyn pixeval_filters::completions::FilterStorageProvider>,
    encoder: Box<dyn pixeval_download::plan::DownloadFormatEncoder>,
) -> Result<MobileCallbackReport, String> {
    tokio::task::spawn_blocking(move || {
        let storage: Arc<dyn pixeval_filters::completions::FilterStorageProvider> = storage.into();
        let workers: Vec<_> = (0..4)
            .map(|_| {
                let storage = storage.clone();
                std::thread::spawn(move || {
                    (
                        storage.query_search_history_tags("probe".into(), 8),
                        storage.query_subscription_authors("probe".into(), 8),
                    )
                })
            })
            .collect();
        let mut tags = Vec::new();
        let mut authors = Vec::new();
        let mut worker_failed = false;
        for worker in workers {
            match worker.join() {
                Ok((tag_results, author_results)) => {
                    tags.extend(tag_results.into_iter().map(|tag| tag.name));
                    authors.extend(author_results.into_iter().map(|author| author.name));
                }
                Err(_) => worker_failed = true,
            }
        }
        if worker_failed {
            return Err("Callback worker panicked".into());
        }
        let encoder_result =
            encoder.encode_static_image("source".into(), "destination".into(), "probe".into());
        Ok(MobileCallbackReport {
            tag_names: tags,
            author_names: authors,
            encoder_result,
            completed_workers: 4,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod download_recovery;
#[cfg(test)]
mod image_network_tests;
mod help;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_relative_or_empty_directories() {
        for value in ["", "relative/profile"] {
            assert!(
                normalize_directories(MobileDirectories {
                    data: value.into(),
                    cache: value.into(),
                    downloads: value.into(),
                })
                .is_err()
            );
        }
    }
    #[test]
    fn oauth_codes_only_come_from_known_callback_routes() {
        assert_eq!(
            mobile_oauth_code("pixiv://account/login?code=abc%2Bdef".into()).as_deref(),
            Some("abc+def")
        );
        assert!(mobile_oauth_code("https://example.com/?code=secret".into()).is_none());
        assert!(mobile_oauth_code("pixiv://account/login?code=".into()).is_none());
        for invalid in [
            "pixiv://account/login?code=a&code=b",
            "pixiv://user@account/login?code=a",
            "https://app-api.pixiv.net:8443/web/v1/users/auth/pixiv/callback?code=a",
            "pixiv://account/login?code=a#unexpected",
        ] {
            assert!(mobile_oauth_code(invalid.into()).is_none());
        }
    }
}
