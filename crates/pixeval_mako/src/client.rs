// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

use std::future::Future;
use std::net::IpAddr;
use std::pin::Pin;
use std::sync::Arc;

use pixeval_maho::{DnsResolver, MahoConfig, MahoHttpClient, MahoResponse};

use crate::auth::{AuthError, OAuthManager};
use crate::catalog::{
    self, IllustSearchTarget, IllustrationSearchParams, NovelSearchParams, NovelSearchTarget,
    PrivacyRestrict, QueryDate, RankMode, SimpleWorkKind, SortOrder, SpotlightCategory, WorkKind,
};
use crate::models::*;
use crate::stream::{
    CommentFeed, IllustrationFeed, MakoFeed, NovelFeed,
    PageFetchResult, PageFetcher, SeriesFeed, SpotlightFeed, UserFeed,
    WorkFeed,
};
use crate::throttle::RequestThrottler;
use md5::{Digest, Md5};

pub const APP_API_BASE_URL: &str = "https://app-api.pixiv.net";
pub const PIXIV_APP_VERSION: &str = "6.199.0";
pub const PIXIV_OS_VERSION: &str = "15.0";
pub const PIXIV_USER_AGENT: &str = "PixivAndroidApp/6.199.0 (Android 15.0; Pixel 8)";
pub const PIXIV_HASH_SALT: &str = "28c1fdd170a5204386cb1313c7077b34f83e4aaf4aa829ce78c231e05b0bae2c";
pub const PIXIV_REFERER: &str = "https://app-api.pixiv.net/";

pub fn compute_client_hash() -> (String, String) {
    let time_str = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S+00:00").to_string();
    let to_hash = format!("{time_str}{PIXIV_HASH_SALT}");
    let mut hasher = Md5::new();
    hasher.update(to_hash.as_bytes());
    let hash_str = hex::encode(hasher.finalize());
    (time_str, hash_str)
}

fn apply_request_headers(
    builder: pixeval_maho::MahoRequestBuilder,
    token: &str,
    cookie: &Option<String>,
) -> pixeval_maho::MahoRequestBuilder {
    let (client_time, client_hash) = compute_client_hash();
    let mut req = builder
        .header("Authorization", format!("Bearer {token}"))
        .header("User-Agent", PIXIV_USER_AGENT)
        .header("Referer", PIXIV_REFERER)
        .header("App-OS", "android")
        .header("App-OS-Version", PIXIV_OS_VERSION)
        .header("App-Version", PIXIV_APP_VERSION)
        .header("Accept-Language", "zh-CN")
        .header("app-accept-language", "zh-cn")
        .header("X-Client-Time", client_time)
        .header("X-Client-Hash", client_hash);

    if let Some(c) = cookie {
        let trimmed = c.trim();
        if !trimmed.is_empty() {
            req = req.header("Cookie", trimmed);
        }
    }
    req
}

#[cfg(test)]
mod profile_cookie_tests {
    use super::*;

    #[test]
    fn mobile_cookie_survives_network_edits_and_is_scoped_to_pixiv() {
        let client = MakoClient::new(Default::default()).unwrap();
        client.set_profile_cookie(Some("fixture=one".into()));
        client.update_configuration(Default::default()).unwrap();
        assert_eq!(client.cookie_for_url("https://app-api.pixiv.net/v1/user/detail").as_deref(), Some("fixture=one"));
        for other in ["http://www.pixiv.net/", "https://www.pixiv.net:8443/", "https://www.pixiv.net.example/",
            "https://i.pximg.net/", "https://image-mirror.example/"] {
            assert!(client.cookie_for_url(other).is_none());
        }
        client.set_profile_cookie(None);
        assert!(client.cookie_for_url("https://www.pixiv.net/").is_none());
    }
}

#[boltffi::error]
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum MakoError {
    #[error("Network error: {message}")]
    Network { message: String },
    #[error("Authentication error: {message}")]
    Auth { message: String },
    #[error("JSON deserialization error: {message}")]
    Json { message: String },
    #[error("API status error ({code}): {message}")]
    ApiStatus { code: u16, message: String },
    #[error("Unauthorized")]
    Unauthorized,
    #[error("Invalid parameter: {message}")]
    InvalidParameter { message: String },
    #[error("Rate limited: retry after {retry_after_secs}s")]
    RateLimited { retry_after_secs: u64 },
}

#[uniffi::export(callback_interface)]
pub trait MakoSessionCallback: Send + Sync {
    fn on_auth_invalidated(&self, reason: String);
    fn on_rate_limit_encountered(&self, retry_after_seconds: u64);
}

impl From<pixeval_maho::MahoError> for MakoError {
    fn from(err: pixeval_maho::MahoError) -> Self {
        Self::Network {
            message: err.to_string(),
        }
    }
}

impl From<AuthError> for MakoError {
    fn from(err: AuthError) -> Self {
        match err {
            AuthError::Network(e) => Self::Network {
                message: e.to_string(),
            },
            AuthError::AuthFailed(_code, msg) => Self::Auth { message: msg },
            other => Self::Auth {
                message: other.to_string(),
            },
        }
    }
}

impl From<serde_json::Error> for MakoError {
    fn from(err: serde_json::Error) -> Self {
        Self::Json {
            message: err.to_string(),
        }
    }
}

fn url_encode(input: &str) -> String {
    url::form_urlencoded::byte_serialize(input.as_bytes()).collect()
}

#[cfg(test)]
mod token_persistence_tests {
    use super::*;
    #[tokio::test]
    async fn implicit_api_auth_persists_the_current_rotated_token() {
        let client = MakoClient::new(MakoConfigurationDto::default()).unwrap();
        let saved = Arc::new(parking_lot::Mutex::new(String::new()));
        let sink = saved.clone();
        client.set_token_persistence(Some(Arc::new(move |response| {
            *sink.lock() = response.refresh_token.clone();
            Ok(())
        })));
        client.oauth.set_token_response(TokenResponse {
            access_token: "access".into(), refresh_token: "rotated".into(), expires_in: 3600,
            ..Default::default()
        });
        assert_eq!(client.get_access_token_or_refresh().await.unwrap(), "access");
        assert_eq!(*saved.lock(), "rotated");
        client.set_token_persistence(Some(Arc::new(|_| Err("storage unavailable".into()))));
        assert!(matches!(client.get_access_token_or_refresh().await, Err(MakoError::Auth { .. })));
    }
}

type TokenPersistence = Arc<dyn Fn(&TokenResponse) -> Result<(), String> + Send + Sync>;

#[cfg(test)]
#[path = "series_tests.rs"]
mod series_tests;
#[cfg(test)]
#[path = "marker_tests.rs"]
mod marker_tests;

#[derive(uniffi::Object, Clone)]
pub struct MakoClient {
    token_persistence: Arc<parking_lot::RwLock<Option<TokenPersistence>>>,
    http_client: Arc<parking_lot::RwLock<MahoHttpClient>>,
    oauth: Arc<OAuthManager>,
    throttler: Arc<RequestThrottler>,
    maho_config: Arc<MahoConfig>,
    target_filter: Arc<parking_lot::RwLock<String>>,
    mirror_host: Arc<parking_lot::RwLock<Option<String>>>,
    web_cookie: Arc<parking_lot::RwLock<Option<String>>>,
    profile_cookie: Arc<parking_lot::RwLock<Option<String>>>,
    session_callback: Arc<parking_lot::RwLock<Option<Box<dyn MakoSessionCallback>>>>,
    tag_translation_cache: Arc<parking_lot::RwLock<std::collections::HashMap<String, String>>>,
    // Bounded, account-scoped successful content cache; failed/cancelled loads are retryable.
    novel_content_cache: Arc<parking_lot::Mutex<std::collections::VecDeque<(String, i64, NovelContent)>>>,
}

impl Drop for MakoClient {
    fn drop(&mut self) {
        if Arc::strong_count(&self.session_callback) == 1 {
            if let Some(cb) = self.session_callback.write().take() {
                std::thread::spawn(move || drop(cb));
            }
        }
    }
}

impl MakoClient {
    /// Find a novel's one-based reading position across the account's marker pages.
    pub async fn novel_marker_page(&self, novel_id: i64) -> Result<Option<i32>, MakoError> {
        let endpoint = format!("{APP_API_BASE_URL}/v2/novel/markers");
        let mut visited = std::collections::HashSet::from([endpoint.clone()]);
        let mut page = self.get_novel_markers().await?;
        loop {
            if let Some(entry) = page.marked_novels.iter().find(|entry| entry.novel.id == novel_id) {
                return Ok(Some(entry.novel_marker.page));
            }
            let Some(next) = page.next_url else { return Ok(None) };
            let url = url::Url::parse(&next).ok().filter(|url| {
                url.query().is_some() && url.fragment().is_none() &&
                    url[..url::Position::AfterPath] == endpoint
            }).ok_or_else(|| MakoError::InvalidParameter { message: "Invalid novel marker continuation".into() })?;
            if !visited.insert(url.as_str().to_owned()) {
                return Err(MakoError::InvalidParameter { message: "Repeated novel marker continuation".into() });
            }
            page = self.request_get(url.as_str()).await?.json().await?;
        }
    }
    /// Mobile profile secrets are independent of the portable network configuration.
    pub fn set_profile_cookie(&self, cookie: Option<String>) {
        *self.profile_cookie.write() = cookie;
    }

    pub fn has_profile_cookie(&self) -> bool {
        self.profile_cookie.read().is_some()
    }

    fn cookie_for_url(&self, target: &str) -> Option<String> {
        if let Some(cookie) = self.profile_cookie.read().as_ref() {
            let url = url::Url::parse(target).ok()?;
            let trusted = url.scheme() == "https" && url.port_or_known_default() == Some(443)
                && url.username().is_empty() && url.password().is_none()
                && matches!(url.host_str(), Some("app-api.pixiv.net" | "www.pixiv.net" | "pixiv.net"));
            return trusted.then(|| cookie.clone());
        }
        self.web_cookie.read().clone()
    }

    fn catalog_work_feed(&self, url: String, is_novel: bool) -> Arc<WorkFeed> {
        let fetcher = Arc::new(WorkEntryPageFetcher {
            client: self.clone(),
            initial_url: url.clone(),
            is_novel,
        });
        Arc::new(WorkFeed::new(Arc::new(MakoFeed::new(fetcher, Some(url)))))
    }

    fn filter(&self) -> String {
        self.target_filter.read().clone()
    }

    pub fn search_illustration_works(&self, params: &IllustrationSearchParams) -> Arc<WorkFeed> {
        self.catalog_work_feed(catalog::illustration_search_url(&self.filter(), params), false)
    }

    pub fn search_novel_works(&self, params: &NovelSearchParams) -> Arc<WorkFeed> {
        self.catalog_work_feed(catalog::novel_search_url(&self.filter(), params), true)
    }
}

#[derive(uniffi::Object)]
pub struct WorkSeriesQuery {
    detail: Series,
    first: Option<WorkEntry>,
    engine: Arc<WorkFeed>,
}

#[uniffi::export]
impl WorkSeriesQuery {
    pub fn detail(&self) -> Series {
        self.detail.clone()
    }

    pub fn first(&self) -> Option<WorkEntry> {
        self.first.clone()
    }

    pub fn engine(&self) -> Arc<WorkFeed> {
        self.engine.clone()
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl MakoClient {
    #[uniffi::constructor]
    pub fn new(config: MakoConfigurationDto) -> Result<Arc<Self>, MakoError> {
        let http_client = Self::build_client(&config)?;
        let maho_config = http_client.config().clone();
        let target_filter = config
            .target_filter
            .unwrap_or_else(|| "for_android".to_string());
        Ok(Arc::new(Self {
            token_persistence: Arc::new(parking_lot::RwLock::new(None)),
            http_client: Arc::new(parking_lot::RwLock::new(http_client)),
            oauth: Arc::new(OAuthManager::new()),
            throttler: Arc::new(RequestThrottler::new(config.cooldown_ms)),
            maho_config,
            target_filter: Arc::new(parking_lot::RwLock::new(target_filter)),
            mirror_host: Arc::new(parking_lot::RwLock::new(config.mirror_host)),
            web_cookie: Arc::new(parking_lot::RwLock::new(config.web_cookie)),
            profile_cookie: Default::default(),
            session_callback: Arc::new(parking_lot::RwLock::new(None)),
            tag_translation_cache: Arc::new(parking_lot::RwLock::new(std::collections::HashMap::new())),
            novel_content_cache: Arc::new(parking_lot::Mutex::new(std::collections::VecDeque::new())),
        }))
    }

    pub fn set_transport(&self, transport: Option<Box<dyn pixeval_maho::MahoTransport>>) {
        self.http_client.read().set_transport(transport.map(Arc::from));
    }

    pub fn set_session_callback(&self, callback: Option<Box<dyn MakoSessionCallback>>) {
        *self.session_callback.write() = callback;
    }

    pub fn notify_auth_invalidated(&self, reason: &str) {
        if let Some(ref cb) = *self.session_callback.read() {
            cb.on_auth_invalidated(reason.to_string());
        }
    }

    pub fn notify_rate_limit_encountered(&self, retry_after_seconds: u64) {
        if let Some(ref cb) = *self.session_callback.read() {
            cb.on_rate_limit_encountered(retry_after_seconds);
        }
    }

    pub fn update_configuration(&self, config: MakoConfigurationDto) -> Result<(), MakoError> {
        let new_client = Self::build_client(&config)?;
        self.throttler.set_cooldown_ms(config.cooldown_ms);
        {
            let mut current = self.http_client.write();
            new_client.set_transport(current.transport());
            *current = new_client;
        }
        if let Some(tf) = config.target_filter {
            *self.target_filter.write() = tf;
        }
        *self.mirror_host.write() = config.mirror_host;
        *self.web_cookie.write() = config.web_cookie;
        Ok(())
    }

    pub fn set_refresh_token(&self, refresh_token: String) {
        self.novel_content_cache.lock().clear();
        self.oauth.set_refresh_token(refresh_token);
    }

    pub fn clear_token(&self) {
        self.novel_content_cache.lock().clear();
        self.oauth.clear();
    }

    pub fn get_user(&self) -> Option<TokenUser> {
        self.oauth.get_user()
    }

    pub fn set_user(&self, user: TokenUser) {
        self.oauth.set_user(user);
    }

    pub fn get_refresh_token(&self) -> Option<String> {
        self.oauth.get_refresh_token()
    }

    pub fn get_token_response(&self) -> Option<TokenResponse> {
        self.oauth.get_token_response()
    }

    pub async fn identify_token(&self) -> Result<BoolResult, MakoError> {
        match self.refresh_token().await {
            Ok(_) => Ok(BoolResult { success: true }),
            Err(
                MakoError::Auth { .. }
                | MakoError::Unauthorized
                | MakoError::ApiStatus {
                    code: 400..=403, ..
                },
            ) => Ok(BoolResult { success: false }),
            Err(e) => Err(e),
        }
    }

    pub async fn refresh_token(&self) -> Result<TokenResponse, MakoError> {
        let client = self.http_client.read().clone();
        match self.oauth.refresh(&client).await {
            Ok(resp) => {
                self.persist_token(&resp)?;
                Ok(resp)
            },
            Err(e) => {
                if e.invalidates_credentials() {
                    self.oauth.clear();
                    self.notify_auth_invalidated(&e.to_string());
                }
                Err(e.into())
            }
        }
    }

    pub async fn exchange_code(
        &self,
        code: String,
        code_verifier: String,
    ) -> Result<TokenResponse, MakoError> {
        let client = self.http_client.read().clone();
        let response = self
            .oauth
            .exchange_code(&client, &code, &code_verifier)
            .await?;
        self.persist_token(&response)?;
        Ok(response)
    }

    pub async fn get_illustration(&self, id: i64) -> Result<Illustration, MakoError> {
        let filter = self.target_filter.read().clone();
        let url = format!("{APP_API_BASE_URL}/v1/illust/detail?illust_id={id}&filter={filter}");
        let resp = self.request_get(&url).await?;
        let single: SingleIllustrationResponse = resp.json().await?;
        self.cache_tags(&single.illust.tags);
        Ok(single.illust)
    }

    pub async fn get_novel(&self, id: i64) -> Result<Novel, MakoError> {
        let filter = self.target_filter.read().clone();
        let url = format!("{APP_API_BASE_URL}/v2/novel/detail?novel_id={id}&filter={filter}");
        let resp = self.request_get(&url).await?;
        let single: SingleNovelResponse = resp.json().await?;
        self.cache_tags(&single.novel.tags);
        Ok(single.novel)
    }

    pub async fn get_user_detail(&self, id: i64) -> Result<SingleUserResponse, MakoError> {
        if id <= 0 {
            return Err(MakoError::InvalidParameter {
                message: "user_id must be greater than 0".to_string(),
            });
        }
        let filter = self.target_filter.read().clone();
        let url = format!("{APP_API_BASE_URL}/v2/user/detail?user_id={id}&filter={filter}");
        let resp = self.request_get(&url).await?;
        let single: SingleUserResponse = resp.json().await?;
        Ok(single)
    }

    pub async fn get_user_follow_detail(&self, user_id: i64) -> Result<FollowUserDetailResponse, MakoError> {
        if user_id <= 0 {
            return Err(MakoError::InvalidParameter {
                message: "user_id must be greater than 0".to_string(),
            });
        }
        let url = format!("{APP_API_BASE_URL}/v1/user/follow/detail?user_id={user_id}");
        let resp = self.request_get(&url).await?;
        let res: FollowUserDetailResponse = resp.json().await?;
        Ok(res)
    }

    pub async fn get_bookmark_detail(
        &self,
        is_novel: bool,
        id: i64,
    ) -> Result<BookmarkDetail, MakoError> {
        let path = if is_novel {
            "/v2/novel/bookmark/detail?novel_id="
        } else {
            "/v2/illust/bookmark/detail?illust_id="
        };
        let url = format!("{APP_API_BASE_URL}{path}{id}");
        let resp = self.request_get(&url).await?;
        let res: BookmarkDetailResponse = resp.json().await?;
        Ok(res.bookmark_detail)
    }

    pub async fn post_bookmark(
        &self,
        is_novel: bool,
        id: i64,
        restrict: String,
        tags: Option<Vec<String>>,
    ) -> Result<BoolResult, MakoError> {
        let path = if is_novel {
            "/v2/novel/bookmark/add"
        } else {
            "/v2/illust/bookmark/add"
        };
        let id_param_name = if is_novel { "novel_id" } else { "illust_id" };
        let url = format!("{APP_API_BASE_URL}{path}");
        let id_str = id.to_string();

        let mut params: Vec<(&str, &str)> = vec![
            (id_param_name, id_str.as_str()),
            ("restrict", restrict.as_str()),
        ];
        if let Some(ref t_list) = tags {
            for tag in t_list {
                if !tag.trim().is_empty() {
                    params.push(("tags[]", tag.as_str()));
                }
            }
        }

        let resp = self.request_post_form(&url, &params).await?;
        Ok(BoolResult {
            success: resp.status().is_success(),
        })
    }

    pub async fn remove_bookmark(&self, is_novel: bool, id: i64) -> Result<BoolResult, MakoError> {
        let path = if is_novel {
            "/v1/novel/bookmark/delete"
        } else {
            "/v1/illust/bookmark/delete"
        };
        let id_param_name = if is_novel { "novel_id" } else { "illust_id" };
        let url = format!("{APP_API_BASE_URL}{path}");
        let id_str = id.to_string();
        let params = [(id_param_name, id_str.as_str())];

        let resp = self.request_post_form(&url, &params).await?;
        Ok(BoolResult {
            success: resp.status().is_success(),
        })
    }

    pub fn work_recommended(
        &self,
        include_ranking: bool,
        include_privacy: bool,
    ) -> Arc<IllustrationFeed> {
        let filter = self.target_filter.read().clone();
        let initial_url = format!(
            "{APP_API_BASE_URL}/v1/illust/recommended?filter={filter}&include_ranking_illusts={include_ranking}&include_privacy_policy={include_privacy}"
        );
        let fetcher = Arc::new(IllustrationPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(IllustrationFeed::new(Arc::new(
            MakoFeed::new(fetcher, Some(initial_url)),
        )))
    }

    pub fn novel_recommended(
        &self,
        include_ranking: bool,
        include_privacy: bool,
    ) -> Arc<NovelFeed> {
        let filter = self.target_filter.read().clone();
        let initial_url = format!(
            "{APP_API_BASE_URL}/v1/novel/recommended?filter={filter}&include_ranking_novels={include_ranking}&include_privacy_policy={include_privacy}"
        );
        let fetcher = Arc::new(NovelPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(NovelFeed::new(Arc::new(MakoFeed::new(
            fetcher,
            Some(initial_url),
        ))))
    }

    pub fn work_ranking(&self, mode: String, date: Option<String>) -> Arc<IllustrationFeed> {
        let filter = self.target_filter.read().clone();
        let mut initial_url = format!(
            "{APP_API_BASE_URL}/v1/illust/ranking?filter={filter}&mode={}",
            url_encode(&mode)
        );
        if let Some(d) = date {
            initial_url.push_str(&format!("&date={}", url_encode(&d)));
        }
        let fetcher = Arc::new(IllustrationPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(IllustrationFeed::new(Arc::new(
            MakoFeed::new(fetcher, Some(initial_url)),
        )))
    }

    pub fn work_bookmarks(
        &self,
        user_id: i64,
        restrict: String,
        tag: Option<String>,
    ) -> Arc<IllustrationFeed> {
        let initial_url = if user_id <= 0 {
            String::new()
        } else {
            let mut url = format!(
                "{APP_API_BASE_URL}/v1/user/bookmarks/illust?user_id={user_id}&restrict={}",
                url_encode(&restrict)
            );
            if let Some(t) = tag {
                url.push_str(&format!("&tag={}", url_encode(&t)));
            }
            url
        };
        let fetcher = Arc::new(IllustrationPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(IllustrationFeed::new(Arc::new(
            MakoFeed::new(fetcher, Some(initial_url)),
        )))
    }

    pub fn work_new(
        &self,
        content_type: Option<String>,
        max_illust_id: Option<i64>,
    ) -> Arc<IllustrationFeed> {
        let filter = self.target_filter.read().clone();
        let mut initial_url = format!("{APP_API_BASE_URL}/v1/illust/new?filter={filter}");
        if let Some(ref ct) = content_type {
            initial_url.push_str(&format!("&content_type={}", url_encode(ct)));
        }
        if let Some(id) = max_illust_id {
            initial_url.push_str(&format!("&max_illust_id={id}"));
        }
        let fetcher = Arc::new(IllustrationPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(IllustrationFeed::new(Arc::new(
            MakoFeed::new(fetcher, Some(initial_url)),
        )))
    }

    pub fn novel_new(&self, max_novel_id: Option<i64>) -> Arc<NovelFeed> {
        let filter = self.target_filter.read().clone();
        let mut initial_url = format!("{APP_API_BASE_URL}/v1/novel/new?filter={filter}");
        if let Some(id) = max_novel_id {
            initial_url.push_str(&format!("&max_novel_id={id}"));
        }
        let fetcher = Arc::new(NovelPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(NovelFeed::new(Arc::new(MakoFeed::new(
            fetcher,
            Some(initial_url),
        ))))
    }

    pub fn illustration_search_advanced(
        &self,
        params: IllustrationSearchParams,
    ) -> Arc<IllustrationFeed> {
        let initial_url = catalog::illustration_search_url(&self.filter(), &params);
        let fetcher = Arc::new(IllustrationPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(IllustrationFeed::new(Arc::new(
            MakoFeed::new(fetcher, Some(initial_url)),
        )))
    }

    pub fn illustration_search(&self, word: String) -> Arc<IllustrationFeed> {
        self.illustration_search_advanced(IllustrationSearchParams {
            word,
            ..Default::default()
        })
    }

    pub fn novel_search_advanced(&self, params: NovelSearchParams) -> Arc<NovelFeed> {
        let initial_url = catalog::novel_search_url(&self.filter(), &params);
        let fetcher = Arc::new(NovelPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(NovelFeed::new(Arc::new(MakoFeed::new(
            fetcher,
            Some(initial_url),
        ))))
    }

    pub fn novel_search(&self, word: String) -> Arc<NovelFeed> {
        self.novel_search_advanced(NovelSearchParams {
            word,
            ..Default::default()
        })
    }

    pub fn work_search(&self, kind: SimpleWorkKind, word: String) -> Arc<WorkFeed> {
        let filter = self.filter();
        let url = if kind.is_novel() {
            catalog::novel_search_url(
                &filter,
                &NovelSearchParams {
                    word,
                    search_target: NovelSearchTarget::PartialMatchForTags,
                    sort: SortOrder::DateDesc,
                    ..Default::default()
                },
            )
        } else {
            catalog::illustration_search_url(
                &filter,
                &IllustrationSearchParams {
                    word,
                    search_target: IllustSearchTarget::PartialMatchForTags,
                    sort: SortOrder::DateDesc,
                    ..Default::default()
                },
            )
        };
        self.catalog_work_feed(url, kind.is_novel())
    }

    pub fn user_recommended(&self) -> Arc<UserFeed> {
        let filter = self.target_filter.read().clone();
        let initial_url = format!("{APP_API_BASE_URL}/v1/user/recommended?filter={filter}");
        let fetcher = Arc::new(UserPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(UserFeed::new(Arc::new(MakoFeed::new(
            fetcher,
            Some(initial_url),
        ))))
    }

    pub fn user_search(&self, word: String) -> Arc<UserFeed> {
        let filter = self.target_filter.read().clone();
        let initial_url = format!(
            "{APP_API_BASE_URL}/v1/search/user?filter={filter}&word={}",
            url_encode(&word)
        );
        let fetcher = Arc::new(UserPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(UserFeed::new(Arc::new(MakoFeed::new(
            fetcher,
            Some(initial_url),
        ))))
    }

    pub fn user_related(&self, seed_user_id: i64) -> Arc<UserFeed> {
        let initial_url = if seed_user_id <= 0 {
            String::new()
        } else {
            let filter = self.target_filter.read().clone();
            format!("{APP_API_BASE_URL}/v1/user/related?seed_user_id={seed_user_id}&filter={filter}")
        };
        let fetcher = Arc::new(UserPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(UserFeed::new(Arc::new(MakoFeed::new(
            fetcher,
            Some(initial_url),
        ))))
    }

    pub fn user_following(&self, user_id: i64, restrict: String) -> Arc<UserFeed> {
        let initial_url = if user_id <= 0 {
            String::new()
        } else {
            format!(
                "{APP_API_BASE_URL}/v1/user/following?user_id={user_id}&restrict={}",
                url_encode(&restrict)
            )
        };
        let fetcher = Arc::new(UserPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(UserFeed::new(Arc::new(MakoFeed::new(
            fetcher,
            Some(initial_url),
        ))))
    }

    pub fn user_follower(&self, user_id: i64) -> Arc<UserFeed> {
        let initial_url = if user_id <= 0 {
            String::new()
        } else {
            let filter = self.target_filter.read().clone();
            format!("{APP_API_BASE_URL}/v1/user/follower?user_id={user_id}&filter={filter}")
        };
        let fetcher = Arc::new(UserPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(UserFeed::new(Arc::new(MakoFeed::new(
            fetcher,
            Some(initial_url),
        ))))
    }

    pub fn user_mypixiv(&self, user_id: i64) -> Arc<UserFeed> {
        let initial_url = if user_id <= 0 {
            String::new()
        } else {
            format!("{APP_API_BASE_URL}/v1/user/mypixiv?user_id={user_id}")
        };
        let fetcher = Arc::new(UserPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(UserFeed::new(Arc::new(MakoFeed::new(
            fetcher,
            Some(initial_url),
        ))))
    }

    pub async fn post_follow_user(
        &self,
        user_id: i64,
        restrict: String,
    ) -> Result<BoolResult, MakoError> {
        if user_id <= 0 {
            return Err(MakoError::InvalidParameter {
                message: "user_id must be greater than 0".to_string(),
            });
        }
        let url = format!("{APP_API_BASE_URL}/v1/user/follow/add");
        let id_str = user_id.to_string();
        let params = [
            ("user_id", id_str.as_str()),
            ("restrict", restrict.as_str()),
        ];
        let resp = self.request_post_form(&url, &params).await?;
        Ok(BoolResult {
            success: resp.status().is_success(),
        })
    }

    pub async fn remove_follow_user(&self, user_id: i64) -> Result<BoolResult, MakoError> {
        if user_id <= 0 {
            return Err(MakoError::InvalidParameter {
                message: "user_id must be greater than 0".to_string(),
            });
        }
        let url = format!("{APP_API_BASE_URL}/v1/user/follow/delete");
        let id_str = user_id.to_string();
        let params = [("user_id", id_str.as_str())];
        let resp = self.request_post_form(&url, &params).await?;
        Ok(BoolResult {
            success: resp.status().is_success(),
        })
    }

    pub fn work_following(&self, restrict: String) -> Arc<IllustrationFeed> {
        let initial_url = format!(
            "{APP_API_BASE_URL}/v2/illust/follow?restrict={}",
            url_encode(&restrict)
        );
        let fetcher = Arc::new(IllustrationPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(IllustrationFeed::new(Arc::new(
            MakoFeed::new(fetcher, Some(initial_url)),
        )))
    }

    pub fn work_mypixiv(&self) -> Arc<IllustrationFeed> {
        let initial_url = format!("{APP_API_BASE_URL}/v2/illust/mypixiv");
        let fetcher = Arc::new(IllustrationPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(IllustrationFeed::new(Arc::new(
            MakoFeed::new(fetcher, Some(initial_url)),
        )))
    }

    pub fn work_related(&self, illust_id: i64) -> Arc<IllustrationFeed> {
        let filter = self.target_filter.read().clone();
        let initial_url =
            format!("{APP_API_BASE_URL}/v2/illust/related?illust_id={illust_id}&filter={filter}");
        let fetcher = Arc::new(IllustrationPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(IllustrationFeed::new(Arc::new(
            MakoFeed::new(fetcher, Some(initial_url)),
        )))
    }

    pub fn novel_related(&self, novel_id: i64) -> Arc<NovelFeed> {
        let filter = self.target_filter.read().clone();
        let initial_url =
            format!("{APP_API_BASE_URL}/v1/novel/related?novel_id={novel_id}&filter={filter}");
        let fetcher = Arc::new(NovelPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(NovelFeed::new(Arc::new(MakoFeed::new(
            fetcher,
            Some(initial_url),
        ))))
    }

    pub fn work_posted(&self, user_id: i64, work_type: String) -> Arc<IllustrationFeed> {
        let initial_url = if user_id <= 0 {
            String::new()
        } else {
            let filter = self.target_filter.read().clone();
            format!(
                "{APP_API_BASE_URL}/v1/user/illusts?user_id={user_id}&type={}&filter={filter}",
                url_encode(&work_type)
            )
        };
        let fetcher = Arc::new(IllustrationPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(IllustrationFeed::new(Arc::new(
            MakoFeed::new(fetcher, Some(initial_url)),
        )))
    }

    pub fn novel_ranking(&self, mode: String, date: Option<String>) -> Arc<NovelFeed> {
        let filter = self.target_filter.read().clone();
        let mut initial_url = format!(
            "{APP_API_BASE_URL}/v1/novel/ranking?filter={filter}&mode={}",
            url_encode(&mode)
        );
        if let Some(d) = date {
            initial_url.push_str(&format!("&date={}", url_encode(&d)));
        }
        let fetcher = Arc::new(NovelPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(NovelFeed::new(Arc::new(MakoFeed::new(
            fetcher,
            Some(initial_url),
        ))))
    }

    pub fn novel_bookmarks(
        &self,
        user_id: i64,
        restrict: String,
        tag: Option<String>,
    ) -> Arc<NovelFeed> {
        let initial_url = if user_id <= 0 {
            String::new()
        } else {
            let mut url = format!(
                "{APP_API_BASE_URL}/v1/user/bookmarks/novel?user_id={user_id}&restrict={}",
                url_encode(&restrict)
            );
            if let Some(t) = tag {
                url.push_str(&format!("&tag={}", url_encode(&t)));
            }
            url
        };
        let fetcher = Arc::new(NovelPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(NovelFeed::new(Arc::new(MakoFeed::new(
            fetcher,
            Some(initial_url),
        ))))
    }

    pub fn novel_following(&self, restrict: String) -> Arc<NovelFeed> {
        let initial_url = format!(
            "{APP_API_BASE_URL}/v1/novel/follow?restrict={}",
            url_encode(&restrict)
        );
        let fetcher = Arc::new(NovelPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(NovelFeed::new(Arc::new(MakoFeed::new(
            fetcher,
            Some(initial_url),
        ))))
    }

    pub fn novel_mypixiv(&self) -> Arc<NovelFeed> {
        let initial_url = format!("{APP_API_BASE_URL}/v2/novel/mypixiv");
        let fetcher = Arc::new(NovelPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(NovelFeed::new(Arc::new(MakoFeed::new(
            fetcher,
            Some(initial_url),
        ))))
    }

    pub fn novel_posted(&self, user_id: i64) -> Arc<NovelFeed> {
        let initial_url = if user_id <= 0 {
            String::new()
        } else {
            let filter = self.target_filter.read().clone();
            format!("{APP_API_BASE_URL}/v1/user/novels?user_id={user_id}&filter={filter}")
        };
        let fetcher = Arc::new(NovelPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(NovelFeed::new(Arc::new(MakoFeed::new(
            fetcher,
            Some(initial_url),
        ))))
    }

    pub fn novel_series(&self, series_id: i64) -> Arc<NovelFeed> {
        let filter = self.target_filter.read().clone();
        let initial_url =
            format!("{APP_API_BASE_URL}/v2/novel/series?series_id={series_id}&filter={filter}");
        let fetcher = Arc::new(NovelPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(NovelFeed::new(Arc::new(MakoFeed::new(
            fetcher,
            Some(initial_url),
        ))))
    }

    pub fn work_series(&self, series_id: i64) -> Arc<IllustrationFeed> {
        let filter = self.target_filter.read().clone();
        let initial_url = format!(
            "{APP_API_BASE_URL}/v1/illust/series?illust_series_id={series_id}&filter={filter}"
        );
        let fetcher = Arc::new(IllustrationPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(IllustrationFeed::new(Arc::new(
            MakoFeed::new(fetcher, Some(initial_url)),
        )))
    }

    pub async fn work_bookmark_tags(
        &self,
        is_novel: bool,
        user_id: i64,
        restrict: String,
    ) -> Result<Vec<BookmarkTag>, MakoError> {
        if user_id <= 0 {
            return Err(MakoError::InvalidParameter {
                message: "user_id must be greater than 0".to_string(),
            });
        }
        let kind = if is_novel { "novel" } else { "illust" };
        let filter = self.target_filter.read().clone();
        let restrict_enc = url_encode(&restrict);
        let mut current_url = Some(format!(
            "{APP_API_BASE_URL}/v1/user/bookmark-tags/{kind}?user_id={user_id}&restrict={restrict_enc}&filter={filter}"
        ));
        let mut all_tags = Vec::new();
        let mut page_count = 0;
        while let Some(url) = current_url {
            let resp = self.request_get(&url).await?;
            let page: BookmarkTagsResponse = resp.json().await?;
            all_tags.extend(page.bookmark_tags);
            page_count += 1;
            if page_count >= 50 {
                break;
            }
            current_url = page.next_url;
        }
        Ok(all_tags)
    }

    pub async fn work_trending_tags(&self, is_novel: bool) -> Result<Vec<TrendingTag>, MakoError> {
        let kind = if is_novel { "novel" } else { "illust" };
        let filter = self.target_filter.read().clone();
        let url = format!("{APP_API_BASE_URL}/v1/trending-tags/{kind}?filter={filter}");
        let resp = self.request_get(&url).await?;
        let res: TrendingTagResponse = resp.json().await?;
        Ok(res.trend_tags)
    }

    pub async fn get_novel_content(&self, id: i64) -> Result<String, MakoError> {
        let content = self.get_novel_content_structured(id).await?;
        Ok(content.text)
    }

    pub async fn get_novel_content_structured(&self, id: i64) -> Result<NovelContent, MakoError> {
        self.fetch_novel_content_structured(id).await
    }

    /// Reader navigation reuses successful bodies; explicit downloads still fetch fresh content.
    pub async fn get_novel_content_cached(&self, id: i64) -> Result<NovelContent, MakoError> {
        let account = self.oauth.get_user().map(|user| user.id).unwrap_or_default();
        {
            let mut cache = self.novel_content_cache.lock();
            if let Some(index) = cache.iter().position(|(owner, novel_id, _)| owner == &account && *novel_id == id) {
                let entry = cache.remove(index).unwrap();
                let content = entry.2.clone();
                cache.push_back(entry);
                return Ok(content);
            }
        }
        let content = self.fetch_novel_content_structured(id).await?;
        if self.oauth.get_user().map(|user| user.id).unwrap_or_default() == account {
            let mut cache = self.novel_content_cache.lock();
            cache.retain(|(owner, novel_id, _)| owner != &account || *novel_id != id);
            cache.push_back((account, id, content.clone()));
            while cache.len() > 32 { cache.pop_front(); }
        }
        Ok(content)
    }


    pub async fn get_work_comments(
        &self,
        is_novel: bool,
        work_id: i64,
        offset: Option<i64>,
    ) -> Result<CommentsResponse, MakoError> {
        let filter = self.target_filter.read().clone();
        let mut url = if is_novel {
            format!("{APP_API_BASE_URL}/v3/novel/comments?novel_id={work_id}&filter={filter}")
        } else {
            format!("{APP_API_BASE_URL}/v3/illust/comments?illust_id={work_id}&filter={filter}")
        };
        if let Some(off) = offset {
            url.push_str(&format!("&offset={off}"));
        }
        let resp = self.request_get(&url).await?;
        let res: CommentsResponse = resp.json().await?;
        Ok(res)
    }

    pub async fn get_work_comment_replies(
        &self,
        is_novel: bool,
        comment_id: i64,
        offset: Option<i64>,
    ) -> Result<CommentsResponse, MakoError> {
        let filter = self.target_filter.read().clone();
        let mut url = if is_novel {
            format!(
                "{APP_API_BASE_URL}/v2/novel/comment/replies?comment_id={comment_id}&filter={filter}"
            )
        } else {
            format!(
                "{APP_API_BASE_URL}/v2/illust/comment/replies?comment_id={comment_id}&filter={filter}"
            )
        };
        if let Some(off) = offset {
            url.push_str(&format!("&offset={off}"));
        }
        let resp = self.request_get(&url).await?;
        let res: CommentsResponse = resp.json().await?;
        Ok(res)
    }

    pub async fn get_search_options(&self) -> Result<SearchOptions, MakoError> {
        let url = format!("{APP_API_BASE_URL}/v1/search/options");
        let resp = self.request_get(&url).await?;
        let raw: SearchOptionsRaw = resp.json().await?;
        Ok(SearchOptions {
            illust: IllustrationSearchOptions {
                bookmark_ranges: raw.illust.bookmark_ranges,
                show_ai_condition: raw.illust.show_ai_condition,
                languages: raw.illust.lang.options,
                tools: raw.illust.tool.options,
            },
            novel: NovelSearchOptions {
                bookmark_ranges: raw.novel.bookmark_ranges,
                show_ai_condition: raw.novel.show_ai_condition,
                languages: raw.novel.lang.options,
                genres: raw.novel.genre.options,
                word_count_supported_languages: raw.novel.word_count_supported_languages,
            },
        })
    }

    pub async fn add_work_comment(
        &self,
        is_novel: bool,
        work_id: i64,
        comment: String,
        parent_comment_id: Option<i64>,
        stamp_id: Option<i64>,
    ) -> Result<Option<CommentRecord>, MakoError> {
        let url = if is_novel {
            format!("{APP_API_BASE_URL}/v1/novel/comment/add")
        } else {
            format!("{APP_API_BASE_URL}/v1/illust/comment/add")
        };
        let id_param = if is_novel { "novel_id" } else { "illust_id" };
        let id_str = work_id.to_string();
        let parent_str;
        let stamp_str;
        let mut params = vec![(id_param, id_str.as_str())];
        if !comment.is_empty() {
            params.push(("comment", comment.as_str()));
        }
        if let Some(parent) = parent_comment_id {
            parent_str = parent.to_string();
            params.push(("parent_comment_id", parent_str.as_str()));
        }
        if let Some(stamp) = stamp_id {
            stamp_str = stamp.to_string();
            params.push(("stamp_id", stamp_str.as_str()));
        }
        let resp = self.request_post_form(&url, &params).await?;
        let res: AddCommentResponse = resp.json().await?;
        Ok(res.comment)
    }

    pub async fn delete_work_comment(
        &self,
        is_novel: bool,
        comment_id: i64,
    ) -> Result<BoolResult, MakoError> {
        let url = if is_novel {
            format!("{APP_API_BASE_URL}/v1/novel/comment/delete")
        } else {
            format!("{APP_API_BASE_URL}/v1/illust/comment/delete")
        };
        let id_str = comment_id.to_string();
        let params = [("comment_id", id_str.as_str())];
        let resp = self.request_post_form(&url, &params).await?;
        Ok(BoolResult {
            success: resp.status().is_success(),
        })
    }

    pub async fn get_work_series_context(
        &self,
        illust_id: i64,
    ) -> Result<MangaSeriesContextResult, MakoError> {
        let filter = self.target_filter.read().clone();
        let url = format!(
            "{APP_API_BASE_URL}/v1/illust-series/illust?illust_id={illust_id}&filter={filter}"
        );
        let resp = self.request_get(&url).await?;
        let raw: MangaSeriesContextResponseRaw = resp.json().await?;
        let series = raw.illust_series_detail.or(raw.series);
        let (content_order, prev_illust, next_illust) = if let Some(ctx) = raw.illust_series_context {
            (ctx.content_order.unwrap_or(0), ctx.prev, ctx.next)
        } else {
            (raw.content_order.unwrap_or(0), raw.prev, raw.next)
        };
        Ok(MangaSeriesContextResult {
            series,
            context: MangaSeriesContextInfo {
                content_order,
                prev_illust,
                next_illust,
            },
        })
    }

    pub async fn add_series_watchlist(
        &self,
        is_novel: bool,
        series_id: i64,
    ) -> Result<BoolResult, MakoError> {
        let kind = if is_novel { "novel" } else { "manga" };
        let url = format!("{APP_API_BASE_URL}/v1/watchlist/{kind}/add");
        let id_str = series_id.to_string();
        let params = [("series_id", id_str.as_str())];
        let resp = self.request_post_form(&url, &params).await?;
        Ok(BoolResult {
            success: resp.status().is_success(),
        })
    }

    pub async fn delete_series_watchlist(
        &self,
        is_novel: bool,
        series_id: i64,
    ) -> Result<BoolResult, MakoError> {
        let kind = if is_novel { "novel" } else { "manga" };
        let url = format!("{APP_API_BASE_URL}/v1/watchlist/{kind}/delete");
        let id_str = series_id.to_string();
        let params = [("series_id", id_str.as_str())];
        let resp = self.request_post_form(&url, &params).await?;
        Ok(BoolResult {
            success: resp.status().is_success(),
        })
    }

    pub async fn search_autocomplete(&self, word: String) -> Result<Vec<Tag>, MakoError> {
        let enc_word = url_encode(&word);
        let url = format!(
            "{APP_API_BASE_URL}/v2/search/autocomplete?word={enc_word}&merge_plain_keyword_results=true"
        );
        let resp = self.request_get(&url).await?;
        let res: AutocompleteResponse = resp.json().await?;
        let mut tags = res.tags;
        if tags.is_empty() && !res.search_auto_complete_keywords.is_empty() {
            tags = res
                .search_auto_complete_keywords
                .into_iter()
                .map(|name| Tag {
                    name,
                    translated_name: None,
                })
                .collect();
        }
        Ok(tags)
    }

    pub async fn get_ai_show_settings(&self) -> Result<AiShowSettingsResponse, MakoError> {
        let url = format!("{APP_API_BASE_URL}/v1/user/ai-show-settings");
        let resp = self.request_get(&url).await?;
        let res: AiShowSettingsResponse = resp.json().await?;
        Ok(res)
    }

    pub async fn post_ai_show_settings(
        &self,
        show_ai: bool,
    ) -> Result<AiShowSettingsResponse, MakoError> {
        let url = format!("{APP_API_BASE_URL}/v1/user/ai-show-settings/edit");
        let show_ai_str = show_ai.to_string();
        let params = [("show_ai", show_ai_str.as_str())];
        let resp = self.request_post_form(&url, &params).await?;
        let res: AiShowSettingsResponse = resp.json().await?;
        Ok(res)
    }

    pub async fn get_restricted_mode_settings(
        &self,
    ) -> Result<RestrictedModeSettingsResponse, MakoError> {
        let url = format!("{APP_API_BASE_URL}/v1/user/restricted-mode-settings");
        let resp = self.request_get(&url).await?;
        let res: RestrictedModeSettingsResponse = resp.json().await?;
        Ok(res)
    }

    pub async fn post_restricted_mode_settings(
        &self,
        restricted_mode: bool,
    ) -> Result<RestrictedModeSettingsResponse, MakoError> {
        let url = format!("{APP_API_BASE_URL}/v1/user/restricted-mode-settings");
        let mode_str = restricted_mode.to_string();
        let params = [("is_restricted_mode_enabled", mode_str.as_str())];
        let resp = self.request_post_form(&url, &params).await?;
        let res: RestrictedModeSettingsResponse = resp.json().await?;
        Ok(res)
    }

    pub async fn get_ugoira_metadata(&self, illust_id: i64) -> Result<UgoiraMetadata, MakoError> {
        let url = format!("{APP_API_BASE_URL}/v1/ugoira/metadata?illust_id={illust_id}");
        let resp = self.request_get(&url).await?;
        let res: UgoiraMetadataResponse = resp.json().await?;
        Ok(res.ugoira_metadata)
    }

    pub fn work_series_watchlist(&self, is_novel: bool) -> Arc<SeriesFeed> {
        let kind = if is_novel { "novel" } else { "manga" };
        let initial_url = format!("{APP_API_BASE_URL}/v1/watchlist/{kind}");
        let fetcher = Arc::new(SeriesPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(SeriesFeed::new(Arc::new(MakoFeed::new(
            fetcher,
            Some(initial_url),
        ))))
    }

    pub fn spotlight_articles(&self, category: Option<String>) -> Arc<SpotlightFeed> {
        let filter = self.target_filter.read().clone();
        let cat = category.unwrap_or_else(|| "all".to_string());
        let initial_url = format!(
            "{APP_API_BASE_URL}/v1/spotlight/articles?category={}&filter={filter}",
            url_encode(&cat)
        );
        let fetcher = Arc::new(SpotlightPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(SpotlightFeed::new(Arc::new(MakoFeed::new(
            fetcher,
            Some(initial_url),
        ))))
    }

    // ==================== Popular Preview ====================
    pub async fn popular_preview_illust(
        &self,
        word: String,
        search_target: Option<String>,
        search_ai_type: Option<i32>,
        start_date: Option<String>,
        end_date: Option<String>,
    ) -> Result<Vec<Illustration>, MakoError> {
        let filter = self.target_filter.read().clone();
        let mut url = format!(
            "{APP_API_BASE_URL}/v1/search/popular-preview/illust?filter={filter}&include_translated_tag_results=true&merge_plain_keyword_results=true&word={}",
            url_encode(&word)
        );
        if let Some(st) = search_target {
            url.push_str(&format!("&search_target={}", url_encode(&st)));
        }
        if let Some(ai) = search_ai_type {
            url.push_str(&format!("&search_ai_type={ai}"));
        }
        if let Some(sd) = start_date {
            url.push_str(&format!("&start_date={}", url_encode(&sd)));
        }
        if let Some(ed) = end_date {
            url.push_str(&format!("&end_date={}", url_encode(&ed)));
        }
        let resp = self.request_get(&url).await?;
        let res: SearchPopularPreviewIllustsResponse = resp.json().await?;
        Ok(res.illusts)
    }

    pub async fn popular_preview_novel(
        &self,
        word: String,
        search_target: Option<String>,
        search_ai_type: Option<i32>,
        start_date: Option<String>,
        end_date: Option<String>,
    ) -> Result<Vec<Novel>, MakoError> {
        let mut url = format!(
            "{APP_API_BASE_URL}/v1/search/popular-preview/novel?include_translated_tag_results=true&merge_plain_keyword_results=true&word={}",
            url_encode(&word)
        );
        if let Some(st) = search_target {
            url.push_str(&format!("&search_target={}", url_encode(&st)));
        }
        if let Some(ai) = search_ai_type {
            url.push_str(&format!("&search_ai_type={ai}"));
        }
        if let Some(sd) = start_date {
            url.push_str(&format!("&start_date={}", url_encode(&sd)));
        }
        if let Some(ed) = end_date {
            url.push_str(&format!("&end_date={}", url_encode(&ed)));
        }
        let resp = self.request_get(&url).await?;
        let res: SearchPopularPreviewNovelsResponse = resp.json().await?;
        Ok(res.novels)
    }

    // ==================== Novel Markers ====================
    pub async fn get_novel_markers(&self) -> Result<MarkedNovelsResponse, MakoError> {
        let url = format!("{APP_API_BASE_URL}/v2/novel/markers");
        let resp = self.request_get(&url).await?;
        let res: MarkedNovelsResponse = resp.json().await?;
        Ok(res)
    }

    pub async fn add_novel_marker(&self, novel_id: i64, page: i32) -> Result<BoolResult, MakoError> {
        let url = format!("{APP_API_BASE_URL}/v1/novel/marker/add");
        let nid_str = novel_id.to_string();
        let page_str = page.to_string();
        let params = [
            ("novel_id", nid_str.as_str()),
            ("page", page_str.as_str()),
        ];
        let _ = self.request_post_form(&url, &params).await?;
        Ok(BoolResult { success: true })
    }

    pub async fn delete_novel_marker(&self, novel_id: i64) -> Result<BoolResult, MakoError> {
        let url = format!("{APP_API_BASE_URL}/v1/novel/marker/delete");
        let nid_str = novel_id.to_string();
        let params = [
            ("novel_id", nid_str.as_str()),
        ];
        let _ = self.request_post_form(&url, &params).await?;
        Ok(BoolResult { success: true })
    }

    // ==================== Liked / Bookmark Users ====================
    pub async fn get_illust_bookmark_users(&self, illust_id: i64) -> Result<LikedWorkUsersResponse, MakoError> {
        let filter = self.target_filter.read().clone();
        let url = format!("{APP_API_BASE_URL}/v1/illust/bookmark/users?filter={filter}&illust_id={illust_id}");
        let resp = self.request_get(&url).await?;
        let res: LikedWorkUsersResponse = resp.json().await?;
        Ok(res)
    }

    pub async fn get_novel_bookmark_users(&self, novel_id: i64) -> Result<LikedWorkUsersResponse, MakoError> {
        let url = format!("{APP_API_BASE_URL}/v1/novel/bookmark/users?novel_id={novel_id}");
        let resp = self.request_get(&url).await?;
        let res: LikedWorkUsersResponse = resp.json().await?;
        Ok(res)
    }

    // ==================== Bookmark Search ====================
    pub fn search_bookmark_illust(
        &self,
        restrict: String,
        bookmark_tag: Option<String>,
        illust_tag: Option<String>,
        bookmark_period: Option<String>,
        order: Option<String>,
    ) -> Arc<IllustrationFeed> {
        let mut initial_url = format!(
            "{APP_API_BASE_URL}/v1/search/bookmark/illust?bookmark_restrict={}",
            url_encode(&restrict)
        );
        if let Some(bt) = bookmark_tag {
            initial_url.push_str(&format!("&bookmark_tag={}", url_encode(&bt)));
        }
        if let Some(it) = illust_tag {
            initial_url.push_str(&format!("&illust_tag={}", url_encode(&it)));
        }
        if let Some(bp) = bookmark_period {
            initial_url.push_str(&format!("&bookmark_period={}", url_encode(&bp)));
        }
        if let Some(ord) = order {
            initial_url.push_str(&format!("&order={}", url_encode(&ord)));
        }
        let fetcher = Arc::new(IllustrationPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(IllustrationFeed::new(Arc::new(
            MakoFeed::new(fetcher, Some(initial_url)),
        )))
    }

    pub fn search_bookmark_novel(
        &self,
        restrict: String,
        bookmark_tag: Option<String>,
        novel_tag: Option<String>,
        bookmark_period: Option<String>,
        order: Option<String>,
    ) -> Arc<NovelFeed> {
        let mut initial_url = format!(
            "{APP_API_BASE_URL}/v1/search/bookmark/novel?bookmark_restrict={}",
            url_encode(&restrict)
        );
        if let Some(bt) = bookmark_tag {
            initial_url.push_str(&format!("&bookmark_tag={}", url_encode(&bt)));
        }
        if let Some(nt) = novel_tag {
            initial_url.push_str(&format!("&novel_tag={}", url_encode(&nt)));
        }
        if let Some(bp) = bookmark_period {
            initial_url.push_str(&format!("&bookmark_period={}", url_encode(&bp)));
        }
        if let Some(ord) = order {
            initial_url.push_str(&format!("&order={}", url_encode(&ord)));
        }
        let fetcher = Arc::new(NovelPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(NovelFeed::new(Arc::new(
            MakoFeed::new(fetcher, Some(initial_url)),
        )))
    }

    // ==================== Cloud Mute ====================
    pub async fn get_mute_list(&self) -> Result<MuteListResponse, MakoError> {
        let url = format!("{APP_API_BASE_URL}/v1/mute/list");
        let resp = self.request_get(&url).await?;
        let res: MuteListResponse = resp.json().await?;
        Ok(res)
    }

    pub async fn edit_mute_list(
        &self,
        add_user_ids: Vec<i64>,
        delete_user_ids: Vec<i64>,
        add_tags: Vec<String>,
        delete_tags: Vec<String>,
    ) -> Result<BoolResult, MakoError> {
        let url = format!("{APP_API_BASE_URL}/v1/mute/edit");
        let mut params: Vec<(&str, String)> = Vec::new();
        for id in &add_user_ids {
            params.push(("add_user_ids[]", id.to_string()));
        }
        for id in &delete_user_ids {
            params.push(("delete_user_ids[]", id.to_string()));
        }
        for tag in &add_tags {
            params.push(("add_tags[]", tag.clone()));
        }
        for tag in &delete_tags {
            params.push(("delete_tags[]", tag.clone()));
        }
        let ref_params: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let _ = self.request_post_form(&url, &ref_params).await?;
        Ok(BoolResult { success: true })
    }

    // ==================== Stamps & Emojis ====================
    pub async fn get_stamps(&self) -> Result<StampListResponse, MakoError> {
        let url = format!("{APP_API_BASE_URL}/v1/stamps");
        let resp = self.request_get(&url).await?;
        let res: StampListResponse = resp.json().await?;
        Ok(res)
    }

    pub async fn get_emojis(&self) -> Result<EmojiResponse, MakoError> {
        let url = format!("{APP_API_BASE_URL}/v1/emoji");
        let resp = self.request_get(&url).await?;
        let res: EmojiResponse = resp.json().await?;
        Ok(res)
    }

    // ==================== Browsing History ====================
    pub fn browsing_history_illusts(&self) -> Arc<IllustrationFeed> {
        let initial_url = format!("{APP_API_BASE_URL}/v1/user/browsing-history/illusts");
        let fetcher = Arc::new(IllustrationPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(IllustrationFeed::new(Arc::new(
            MakoFeed::new(fetcher, Some(initial_url)),
        )))
    }

    pub fn browsing_history_novels(&self) -> Arc<NovelFeed> {
        let initial_url = format!("{APP_API_BASE_URL}/v1/user/browsing-history/novels");
        let fetcher = Arc::new(NovelPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(NovelFeed::new(Arc::new(
            MakoFeed::new(fetcher, Some(initial_url)),
        )))
    }

    pub async fn add_browsing_history_illust(&self, illust_id: i64) -> Result<BoolResult, MakoError> {
        let url = format!("{APP_API_BASE_URL}/v2/user/browsing-history/illust/add");
        let body_json = serde_json::json!({
            "histories": [
                {
                    "illust_id": illust_id,
                    "view_name": "illust_viewer"
                }
            ]
        }).to_string();
        let _ = self.request_post_json(&url, &body_json).await?;
        Ok(BoolResult { success: true })
    }

    pub async fn add_browsing_history_novel(&self, novel_id: i64) -> Result<BoolResult, MakoError> {
        let url = format!("{APP_API_BASE_URL}/v2/user/browsing-history/novel/add");
        let nid_str = novel_id.to_string();
        let params = [
            ("novel_ids[]", nid_str.as_str()),
        ];
        let _ = self.request_post_form(&url, &params).await?;
        Ok(BoolResult { success: true })
    }

    pub fn cache_tag_translation(&self, name: String, translated_name: String) {
        if !name.is_empty() && !translated_name.is_empty() {
            self.tag_translation_cache.write().insert(name, translated_name);
        }
    }

    pub fn translate_tag(&self, name: String) -> Option<String> {
        self.tag_translation_cache.read().get(&name).cloned()
    }

    pub fn get_cached_tag_translations(&self) -> std::collections::HashMap<String, String> {
        self.tag_translation_cache.read().clone()
    }

    pub fn ranking_max_date(&self) -> String {
        catalog::ranking_max_date()
            .format()
            .unwrap_or_else(|_| "1970-01-01".to_string())
    }

    pub fn ranking_max_query_date(&self) -> QueryDate {
        catalog::ranking_max_date()
    }

    pub async fn set_bookmark(
        &self,
        kind: SimpleWorkKind,
        id: i64,
        favorite: bool,
        restrict: PrivacyRestrict,
        tags: Option<Vec<String>>,
    ) -> Result<BoolResult, MakoError> {
        if favorite {
            self.post_bookmark(kind.is_novel(), id, restrict.as_str().to_string(), tags)
                .await
        } else {
            self.remove_bookmark(kind.is_novel(), id).await
        }
    }

    pub async fn set_follow(
        &self,
        user_id: i64,
        follow: bool,
        restrict: PrivacyRestrict,
    ) -> Result<BoolResult, MakoError> {
        if follow {
            self.post_follow_user(user_id, restrict.as_str().to_string()).await
        } else {
            self.remove_follow_user(user_id).await
        }
    }

    pub fn rank_modes_for(&self, kind: SimpleWorkKind) -> Vec<RankMode> {
        RankMode::supported_for(kind)
    }

    pub fn work_ranking_unified(
        &self,
        kind: SimpleWorkKind,
        mode: RankMode,
        date: Option<QueryDate>,
    ) -> Result<Arc<WorkFeed>, MakoError> {
        let url = catalog::work_ranking_url(&self.filter(), kind, mode, date.as_ref())?;
        Ok(self.catalog_work_feed(url, kind.is_novel()))
    }

    pub fn work_recommended_unified(&self, kind: WorkKind) -> Arc<WorkFeed> {
        let url = catalog::work_recommended_url(&self.filter(), kind);
        self.catalog_work_feed(url, kind.is_novel())
    }

    pub fn work_new_unified(&self, kind: WorkKind) -> Arc<WorkFeed> {
        let url = catalog::work_new_url(&self.filter(), kind);
        self.catalog_work_feed(url, kind.is_novel())
    }

    pub fn work_following_unified(&self, kind: SimpleWorkKind, restrict: PrivacyRestrict) -> Arc<WorkFeed> {
        self.catalog_work_feed(catalog::work_following_url(kind, restrict), kind.is_novel())
    }

    pub fn work_bookmarks_unified(
        &self,
        kind: SimpleWorkKind,
        user_id: i64,
        restrict: PrivacyRestrict,
        tag: Option<String>,
    ) -> Arc<WorkFeed> {
        self.catalog_work_feed(
            catalog::work_bookmarks_url(kind, user_id, restrict, tag.as_deref()),
            kind.is_novel(),
        )
    }

    pub fn work_posted_unified(&self, kind: WorkKind, user_id: i64) -> Arc<WorkFeed> {
        self.catalog_work_feed(
            catalog::work_posted_url(&self.filter(), kind, user_id),
            kind.is_novel(),
        )
    }

    pub fn work_related_unified(&self, kind: SimpleWorkKind, id: i64) -> Arc<WorkFeed> {
        self.catalog_work_feed(
            catalog::work_related_url(&self.filter(), kind, id),
            kind.is_novel(),
        )
    }

    pub fn work_mypixiv_unified(&self, kind: SimpleWorkKind) -> Arc<WorkFeed> {
        self.catalog_work_feed(catalog::work_mypixiv_url(kind), kind.is_novel())
    }

    pub fn search_bookmark_works_unified(
        &self,
        kind: SimpleWorkKind,
        restrict: PrivacyRestrict,
        bookmark_tag: Option<String>,
        work_tag: Option<String>,
        bookmark_period: Option<String>,
        order: Option<String>,
    ) -> Arc<WorkFeed> {
        self.catalog_work_feed(
            catalog::search_bookmark_works_url(
                kind,
                restrict,
                bookmark_tag.as_deref(),
                work_tag.as_deref(),
                bookmark_period.as_deref(),
                order.as_deref(),
            ),
            kind.is_novel(),
        )
    }

    pub fn browsing_history_unified(&self, kind: SimpleWorkKind) -> Arc<WorkFeed> {
        self.catalog_work_feed(catalog::browsing_history_url(kind), kind.is_novel())
    }

    pub fn work_series_unified(&self, kind: SimpleWorkKind, series_id: i64) -> Arc<WorkFeed> {
        self.catalog_work_feed(
            catalog::work_series_url(&self.filter(), kind, series_id),
            kind.is_novel(),
        )
    }

    pub fn spotlight(&self, category: SpotlightCategory) -> Arc<SpotlightFeed> {
        let initial_url = catalog::spotlight_url(&self.filter(), category);
        let fetcher = Arc::new(SpotlightPageFetcher {
            client: self.clone(),
            initial_url: initial_url.clone(),
        });
        Arc::new(SpotlightFeed::new(Arc::new(MakoFeed::new(
            fetcher,
            Some(initial_url),
        ))))
    }

    pub async fn get_work_series(
        &self,
        kind: SimpleWorkKind,
        series_id: i64,
    ) -> Result<Arc<WorkSeriesQuery>, MakoError> {
        let url = catalog::work_series_url(&self.filter(), kind, series_id);
        let response: serde_json::Value = self.request_get(&url).await?.json().await?;
        let detail_key = if kind.is_novel() { "novel_series_detail" } else { "illust_series_detail" };
        let mut detail: Series = serde_json::from_value(response[detail_key].clone())
            .map_err(|e| MakoError::Json { message: e.to_string() })?;
        if detail.cover_url.is_none() {
            detail.cover_url = response[detail_key]["cover_image_urls"]["medium"].as_str().map(str::to_owned);
        }
        let (first, items, next_url) = if kind.is_novel() {
            let page: NovelResponse = serde_json::from_value(response.clone())
                .map_err(|e| MakoError::Json { message: e.to_string() })?;
            let first = serde_json::from_value::<Novel>(response["novel_series_first_novel"].clone()).ok()
                .or_else(|| page.novels.first().cloned()).map(|novel| WorkEntry::NovelWork { novel });
            (first, page.novels.into_iter().map(|novel| WorkEntry::NovelWork { novel }).collect(), page.next_url)
        } else {
            let page: IllustrationResponse = serde_json::from_value(response.clone())
                .map_err(|e| MakoError::Json { message: e.to_string() })?;
            let first = serde_json::from_value::<Illustration>(response["illust_series_first_illust"].clone()).ok()
                .or_else(|| page.illusts.first().cloned()).map(|illustration| WorkEntry::Illust { illustration });
            (first, page.illusts.into_iter().map(|illustration| WorkEntry::Illust { illustration }).collect(), page.next_url)
        };
        let fetcher = Arc::new(WorkEntryPageFetcher { client: self.clone(), initial_url: url, is_novel: kind.is_novel() });
        let engine = Arc::new(WorkFeed::new(Arc::new(MakoFeed::with_initial_page(fetcher, items, next_url))));
        Ok(Arc::new(WorkSeriesQuery { detail, first, engine }))
    }

    pub fn work_comments(&self, kind: SimpleWorkKind, work_id: i64) -> Arc<CommentFeed> {
        let url = catalog::work_comments_url(&self.filter(), kind, work_id);
        let fetcher = Arc::new(CommentPageFetcher {
            client: self.clone(),
            initial_url: url.clone(),
        });
        let engine = Arc::new(MakoFeed::new(fetcher, Some(url)));
        Arc::new(CommentFeed::new(engine))
    }

    pub fn work_comment_replies(&self, kind: SimpleWorkKind, comment_id: i64) -> Arc<CommentFeed> {
        let url = catalog::work_comment_replies_url(&self.filter(), kind, comment_id);
        let fetcher = Arc::new(CommentPageFetcher {
            client: self.clone(),
            initial_url: url.clone(),
        });
        let engine = Arc::new(MakoFeed::new(fetcher, Some(url)));
        Arc::new(CommentFeed::new(engine))
    }

    pub fn user_following_unified(&self, user_id: i64, restrict: PrivacyRestrict) -> Arc<UserFeed> {
        self.user_following(user_id, restrict.as_str().to_string())
    }

    pub async fn work_bookmark_tags_unified(
        &self,
        kind: SimpleWorkKind,
        user_id: i64,
        restrict: PrivacyRestrict,
    ) -> Result<Vec<BookmarkTag>, MakoError> {
        self.work_bookmark_tags(kind.is_novel(), user_id, restrict.as_str().to_string())
            .await
    }

    pub async fn work_trending_tags_unified(
        &self,
        kind: SimpleWorkKind,
    ) -> Result<Vec<TrendingTag>, MakoError> {
        self.work_trending_tags(kind.is_novel()).await
    }

    pub fn work_series_watchlist_unified(&self, kind: SimpleWorkKind) -> Arc<SeriesFeed> {
        self.work_series_watchlist(kind.is_novel())
    }

    pub async fn get_bookmark_detail_unified(
        &self,
        kind: SimpleWorkKind,
        id: i64,
    ) -> Result<BookmarkDetail, MakoError> {
        self.get_bookmark_detail(kind.is_novel(), id).await
    }

    pub async fn add_work_comment_unified(
        &self,
        kind: SimpleWorkKind,
        parent_id: i64,
        comment: Option<String>,
        parent_comment_id: Option<i64>,
        stamp_id: Option<i32>,
    ) -> Result<CommentRecord, MakoError> {
        let comment_str = comment.clone().unwrap_or_default();
        let rec_opt = self.add_work_comment(
            kind.is_novel(),
            parent_id,
            comment_str.clone(),
            parent_comment_id,
            stamp_id.map(|s| s as i64),
        ).await?;

        if let Some(rec) = rec_opt {
            Ok(rec)
        } else {
            let current_user = self.get_user().map(|u| User {
                id: u.id.parse::<i64>().unwrap_or(0),
                name: u.name,
                account: u.account,
                profile_image_urls: u.profile_image_urls,
                is_followed: false,
                comment: None,
                sample_work_thumbnails: Vec::new(),
            }).unwrap_or_default();

            Ok(CommentRecord {
                id: 0,
                comment: comment_str,
                date: chrono::Utc::now().to_rfc3339(),
                user: current_user,
                has_replies: false,
                stamp: stamp_id.map(|id| StampInfo {
                    stamp_id: id as i64,
                    stamp_url: String::new(),
                }),
            })
        }
    }

    pub async fn delete_work_comment_unified(
        &self,
        kind: SimpleWorkKind,
        comment_id: i64,
    ) -> Result<BoolResult, MakoError> {
        self.delete_work_comment(kind.is_novel(), comment_id).await
    }

    pub async fn get_work_series_detail(
        &self,
        is_novel: bool,
        series_id: i64,
    ) -> Result<WorkSeriesDetailResult, MakoError> {
        let kind = if is_novel { SimpleWorkKind::Novel } else { SimpleWorkKind::Illustration };
        let query = self.get_work_series(kind, series_id).await?;
        let (first_work_id, first_work_title) = match query.first() {
            Some(WorkEntry::NovelWork { novel }) => (Some(novel.id), Some(novel.title)),
            Some(WorkEntry::Illust { illustration }) => (Some(illustration.id), Some(illustration.title)),
            None => (None, None),
        };
        let detail = query.detail();
        Ok(WorkSeriesDetailResult {
            total_works_count: detail.published_content_count.unwrap_or(0),
            detail, first_work_id, first_work_title,
        })
    }

    pub async fn set_series_watchlist(
        &self,
        is_novel: bool,
        series_id: i64,
        watch: bool,
    ) -> Result<BoolResult, MakoError> {
        if watch {
            self.add_series_watchlist(is_novel, series_id).await
        } else {
            self.delete_series_watchlist(is_novel, series_id).await
        }
    }

    pub async fn set_series_watchlist_unified(
        &self,
        kind: SimpleWorkKind,
        series_id: i64,
        watch: bool,
    ) -> Result<BoolResult, MakoError> {
        self.set_series_watchlist(kind.is_novel(), series_id, watch)
            .await
    }
}

impl MakoClient {
    async fn fetch_novel_content_structured(&self, id: i64) -> Result<NovelContent, MakoError> {
        let webview_url =
            format!("{APP_API_BASE_URL}/webview/v2/novel?id={id}&viewer_version=20221031_ai");
        if let Ok(resp) = self.request_get(&webview_url).await {
            if let Ok(html) = resp.text().await {
                if let Some(json_str) = extract_novel_json_from_html(&html) {
                    if let Ok(content) = serde_json::from_str::<NovelContent>(&json_str) {
                        return Ok(content);
                    }
                }
            }
        }

        // Fallback to text endpoint if webview fails
        let text_url = format!("{APP_API_BASE_URL}/v1/novel/text?novel_id={id}");
        let text_resp = self.request_get(&text_url).await?;
        let text = text_resp.text().await.unwrap_or_default();
        Ok(NovelContent {
            id,
            text,
            ..Default::default()
        })
    }

    async fn get_access_token_or_refresh(&self) -> Result<String, MakoError> {
        if let Some(token) = self.oauth.get_valid_access_token() {
            if let Some(response) = self.oauth.get_token_response() {
                self.persist_token(&response)?;
            }
            return Ok(token);
        }
        let resp = self.refresh_token().await?;
        Ok(resp.access_token)
    }

    /// Rust-only hook: credentials are saved before any refreshed session is used.
    /// This deliberately does not change the desktop callback/FFI contract.
    pub fn set_token_persistence(&self, persistence: Option<TokenPersistence>) {
        *self.token_persistence.write() = persistence;
    }

    fn persist_token(&self, response: &TokenResponse) -> Result<(), MakoError> {
        let persistence = self.token_persistence.read().clone();
        if let Some(persist) = persistence {
            persist(response).map_err(|message| MakoError::Auth { message })?;
        }
        Ok(())
    }

    pub async fn request_get(&self, url: &str) -> Result<MahoResponse, MakoError> {
        // Serialize request starts, not response lifetimes: a slow metadata request
        // must not block independent feeds or UI actions.
        self.throttler.throttle().await;
        let token = self.get_access_token_or_refresh().await?;

        let mirror = self.mirror_host.read().clone();
        let target_url = if let Some(ref m) = mirror {
            let trimmed = m.trim();
            if !trimmed.is_empty() {
                url.replace("app-api.pixiv.net", trimmed)
            } else {
                url.to_string()
            }
        } else {
            url.to_string()
        };

        let cookie = self.cookie_for_url(&target_url);
        let client = self.http_client.read().clone();

        let req = apply_request_headers(client.get(&target_url), &token, &cookie);

        let resp = req.send().await?;

        if resp.status() == http::StatusCode::UNAUTHORIZED {
            self.oauth.invalidate_access_token();
            let new_token = self.refresh_token().await?.access_token;
            let retry_req = apply_request_headers(client.get(&target_url), &new_token, &cookie);
            let retry_resp = retry_req.send().await?;
            if retry_resp.status() == http::StatusCode::UNAUTHORIZED {
                self.oauth.clear();
                self.notify_auth_invalidated("unauthorized");
                return Err(MakoError::Unauthorized);
            }
            if retry_resp.status() == http::StatusCode::TOO_MANY_REQUESTS {
                let retry_after_secs = if let Some(header) = retry_resp.headers().get("Retry-After") {
                    if let Ok(val) = header.to_str() {
                        let dur = RequestThrottler::parse_retry_after(val);
                        self.throttler.update_rate_limit(dur);
                        dur.as_secs()
                    } else {
                        self.throttler.update_rate_limit(std::time::Duration::from_secs(60));
                        60
                    }
                } else {
                    self.throttler.update_rate_limit(std::time::Duration::from_secs(60));
                    60
                };
                self.notify_rate_limit_encountered(retry_after_secs);
                return Err(MakoError::RateLimited { retry_after_secs });
            }
            if !retry_resp.status().is_success() {
                let status = retry_resp.status();
                let text = retry_resp.text().await.unwrap_or_default();
                return Err(MakoError::ApiStatus {
                    code: status.as_u16(),
                    message: text,
                });
            }
            return Ok(retry_resp);
        }

        if resp.status() == http::StatusCode::TOO_MANY_REQUESTS {
            let retry_after_secs = if let Some(header) = resp.headers().get("Retry-After") {
                if let Ok(val) = header.to_str() {
                    let dur = RequestThrottler::parse_retry_after(val);
                    self.throttler.update_rate_limit(dur);
                    dur.as_secs()
                } else {
                    self.throttler.update_rate_limit(std::time::Duration::from_secs(60));
                    60
                }
            } else {
                self.throttler.update_rate_limit(std::time::Duration::from_secs(60));
                60
            };
            self.notify_rate_limit_encountered(retry_after_secs);
            return Err(MakoError::RateLimited { retry_after_secs });
        }

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(MakoError::ApiStatus {
                code: status.as_u16(),
                message: text,
            });
        }

        Ok(resp)
    }

    pub async fn request_post_form(
        &self,
        url: &str,
        params: &[(&str, &str)],
    ) -> Result<MahoResponse, MakoError> {
        // Serialize request starts, not response lifetimes: a slow metadata request
        // must not block independent feeds or UI actions.
        self.throttler.throttle().await;
        let token = self.get_access_token_or_refresh().await?;

        let mirror = self.mirror_host.read().clone();
        let target_url = if let Some(ref m) = mirror {
            let trimmed = m.trim();
            if !trimmed.is_empty() {
                url.replace("app-api.pixiv.net", trimmed)
            } else {
                url.to_string()
            }
        } else {
            url.to_string()
        };

        let cookie = self.cookie_for_url(&target_url);
        let client = self.http_client.read().clone();

        let req = apply_request_headers(client.post(&target_url).form(params), &token, &cookie);

        let resp = req.send().await?;

        if resp.status() == http::StatusCode::UNAUTHORIZED {
            self.oauth.invalidate_access_token();
            let new_token = self.refresh_token().await?.access_token;
            let retry_req = apply_request_headers(client.post(&target_url).form(params), &new_token, &cookie);
            let retry_resp = retry_req.send().await?;
            if retry_resp.status() == http::StatusCode::UNAUTHORIZED {
                self.oauth.clear();
                self.notify_auth_invalidated("unauthorized");
                return Err(MakoError::Unauthorized);
            }
            if retry_resp.status() == http::StatusCode::TOO_MANY_REQUESTS {
                let retry_after_secs = if let Some(header) = retry_resp.headers().get("Retry-After") {
                    if let Ok(val) = header.to_str() {
                        let dur = RequestThrottler::parse_retry_after(val);
                        self.throttler.update_rate_limit(dur);
                        dur.as_secs()
                    } else {
                        self.throttler.update_rate_limit(std::time::Duration::from_secs(60));
                        60
                    }
                } else {
                    self.throttler.update_rate_limit(std::time::Duration::from_secs(60));
                    60
                };
                self.notify_rate_limit_encountered(retry_after_secs);
                return Err(MakoError::RateLimited { retry_after_secs });
            }
            if !retry_resp.status().is_success() {
                let status = retry_resp.status();
                let text = retry_resp.text().await.unwrap_or_default();
                return Err(MakoError::ApiStatus {
                    code: status.as_u16(),
                    message: text,
                });
            }
            return Ok(retry_resp);
        }

        if resp.status() == http::StatusCode::TOO_MANY_REQUESTS {
            let retry_after_secs = if let Some(header) = resp.headers().get("Retry-After") {
                if let Ok(val) = header.to_str() {
                    let dur = RequestThrottler::parse_retry_after(val);
                    self.throttler.update_rate_limit(dur);
                    dur.as_secs()
                } else {
                    self.throttler.update_rate_limit(std::time::Duration::from_secs(60));
                    60
                }
            } else {
                self.throttler.update_rate_limit(std::time::Duration::from_secs(60));
                60
            };
            self.notify_rate_limit_encountered(retry_after_secs);
            return Err(MakoError::RateLimited { retry_after_secs });
        }

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(MakoError::ApiStatus {
                code: status.as_u16(),
                message: text,
            });
        }

        Ok(resp)
    }

    pub async fn request_post_json(
        &self,
        url: &str,
        json_body: &str,
    ) -> Result<MahoResponse, MakoError> {
        // Serialize request starts, not response lifetimes: a slow metadata request
        // must not block independent feeds or UI actions.
        self.throttler.throttle().await;
        let token = self.get_access_token_or_refresh().await?;

        let mirror = self.mirror_host.read().clone();
        let target_url = if let Some(ref m) = mirror {
            let trimmed = m.trim();
            if !trimmed.is_empty() {
                url.replace("app-api.pixiv.net", trimmed)
            } else {
                url.to_string()
            }
        } else {
            url.to_string()
        };

        let cookie = self.cookie_for_url(&target_url);
        let client = self.http_client.read().clone();

        let req = apply_request_headers(
            client
                .post(&target_url)
                .header("Content-Type", "application/json")
                .body(bytes::Bytes::copy_from_slice(json_body.as_bytes())),
            &token,
            &cookie,
        );

        let resp = req.send().await?;

        if resp.status() == http::StatusCode::UNAUTHORIZED {
            self.oauth.invalidate_access_token();
            let new_token = self.refresh_token().await?.access_token;
            let retry_req = apply_request_headers(
                client
                    .post(&target_url)
                    .header("Content-Type", "application/json")
                    .body(bytes::Bytes::copy_from_slice(json_body.as_bytes())),
                &new_token,
                &cookie,
            );
            let retry_resp = retry_req.send().await?;
            if retry_resp.status() == http::StatusCode::UNAUTHORIZED {
                self.oauth.clear();
                self.notify_auth_invalidated("unauthorized");
                return Err(MakoError::Unauthorized);
            }
            if retry_resp.status() == http::StatusCode::TOO_MANY_REQUESTS {
                let retry_after_secs = if let Some(header) = retry_resp.headers().get("Retry-After") {
                    if let Ok(val) = header.to_str() {
                        let dur = RequestThrottler::parse_retry_after(val);
                        self.throttler.update_rate_limit(dur);
                        dur.as_secs()
                    } else {
                        self.throttler.update_rate_limit(std::time::Duration::from_secs(60));
                        60
                    }
                } else {
                    self.throttler.update_rate_limit(std::time::Duration::from_secs(60));
                    60
                };
                self.notify_rate_limit_encountered(retry_after_secs);
                return Err(MakoError::RateLimited { retry_after_secs });
            }
            if !retry_resp.status().is_success() {
                let status = retry_resp.status();
                let text = retry_resp.text().await.unwrap_or_default();
                return Err(MakoError::ApiStatus {
                    code: status.as_u16(),
                    message: text,
                });
            }
            return Ok(retry_resp);
        }

        if resp.status() == http::StatusCode::TOO_MANY_REQUESTS {
            let retry_after_secs = if let Some(header) = resp.headers().get("Retry-After") {
                if let Ok(val) = header.to_str() {
                    let dur = RequestThrottler::parse_retry_after(val);
                    self.throttler.update_rate_limit(dur);
                    dur.as_secs()
                } else {
                    self.throttler.update_rate_limit(std::time::Duration::from_secs(60));
                    60
                }
            } else {
                self.throttler.update_rate_limit(std::time::Duration::from_secs(60));
                60
            };
            self.notify_rate_limit_encountered(retry_after_secs);
            return Err(MakoError::RateLimited { retry_after_secs });
        }

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(MakoError::ApiStatus {
                code: status.as_u16(),
                message: text,
            });
        }

        Ok(resp)
    }

    pub(crate) fn cache_tags(&self, tags: &[Tag]) {
        let mut cache = self.tag_translation_cache.write();
        for tag in tags {
            if let Some(ref translated) = tag.translated_name {
                if !tag.name.is_empty() && !translated.is_empty() {
                    cache.insert(tag.name.clone(), translated.clone());
                }
            }
        }
    }

    pub fn maho_config(&self) -> &Arc<MahoConfig> {
        &self.maho_config
    }

    fn build_client(config: &MakoConfigurationDto) -> Result<MahoHttpClient, MakoError> {
        let resolver = DnsResolver::new();
        if config.domain_fronting_enabled {
            for (host, ips) in &config.host_ips {
                let parsed: Vec<IpAddr> = ips.iter().filter_map(|s| s.parse().ok()).collect();
                resolver.set_static_ips(host, parsed);
            }

            for host in [
                pixeval_maho::APP_API_HOST,
                pixeval_maho::OAUTH_HOST,
                pixeval_maho::IMAGE_HOST,
                pixeval_maho::IMAGE_HOST2,
                pixeval_maho::WEB_API_HOST,
                pixeval_maho::ACCOUNT_HOST,
            ] {
                if let Some(ips) = resolver.get_static_ips(host) {
                    resolver.set_static_ips(host, ips);
                }
            }
        }

        let maho_config = Arc::new(MahoConfig {
            enabled: config.domain_fronting_enabled,
            split_delay_ms: config.split_delay_ms,
            dns_resolver: resolver,
        });

        let clean_proxy = config
            .proxy_url
            .as_deref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());

        Ok(MahoHttpClient::new(maho_config, clean_proxy))
    }
}

struct IllustrationPageFetcher {
    client: MakoClient,
    initial_url: String,
}

impl PageFetcher<Illustration> for IllustrationPageFetcher {
    fn fetch_page<'a>(
        &'a self,
        next_url: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = PageFetchResult<Illustration>> + Send + 'a>> {
        Box::pin(async move {
            let url = match next_url {
                Some(u) => u,
                None => {
                    if self.initial_url.is_empty() {
                        return Ok((Vec::new(), None));
                    }
                    &self.initial_url
                }
            };
            let resp = self
                .client
                .request_get(url)
                .await
                .map_err(|e| e.to_string())?;
            let page: IllustrationResponse = resp.json().await.map_err(|e| e.to_string())?;
            for illust in &page.illusts {
                self.client.cache_tags(&illust.tags);
            }
            Ok((page.illusts, page.next_url))
        })
    }
}

struct NovelPageFetcher {
    client: MakoClient,
    initial_url: String,
}

impl PageFetcher<Novel> for NovelPageFetcher {
    fn fetch_page<'a>(
        &'a self,
        next_url: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = PageFetchResult<Novel>> + Send + 'a>> {
        Box::pin(async move {
            let url = match next_url {
                Some(u) => u,
                None => {
                    if self.initial_url.is_empty() {
                        return Ok((Vec::new(), None));
                    }
                    &self.initial_url
                }
            };
            let resp = self
                .client
                .request_get(url)
                .await
                .map_err(|e| e.to_string())?;
            let page: NovelResponse = resp.json().await.map_err(|e| e.to_string())?;
            for novel in &page.novels {
                self.client.cache_tags(&novel.tags);
            }
            Ok((page.novels, page.next_url))
        })
    }
}

struct WorkEntryPageFetcher {
    client: MakoClient,
    initial_url: String,
    is_novel: bool,
}

impl PageFetcher<WorkEntry> for WorkEntryPageFetcher {
    fn fetch_page<'a>(
        &'a self,
        next_url: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = PageFetchResult<WorkEntry>> + Send + 'a>> {
        Box::pin(async move {
            let url = match next_url {
                Some(u) => u,
                None => {
                    if self.initial_url.is_empty() {
                        return Ok((Vec::new(), None));
                    }
                    &self.initial_url
                }
            };
            let resp = self
                .client
                .request_get(url)
                .await
                .map_err(|e| e.to_string())?;

            if self.is_novel {
                let page: NovelResponse = resp.json().await.map_err(|e| e.to_string())?;
                for novel in &page.novels {
                    self.client.cache_tags(&novel.tags);
                }
                let entries: Vec<WorkEntry> = page
                    .novels
                    .into_iter()
                    .map(|novel| WorkEntry::NovelWork { novel })
                    .collect();
                Ok((entries, page.next_url))
            } else {
                let page: IllustrationResponse = resp.json().await.map_err(|e| e.to_string())?;
                for illust in &page.illusts {
                    self.client.cache_tags(&illust.tags);
                }
                let entries: Vec<WorkEntry> = page
                    .illusts
                    .into_iter()
                    .map(|illustration| WorkEntry::Illust { illustration })
                    .collect();
                Ok((entries, page.next_url))
            }
        })
    }
}

struct UserPageFetcher {
    client: MakoClient,
    initial_url: String,
}

impl PageFetcher<User> for UserPageFetcher {
    fn fetch_page<'a>(
        &'a self,
        next_url: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = PageFetchResult<User>> + Send + 'a>> {
        Box::pin(async move {
            let url = match next_url {
                Some(u) => u,
                None => {
                    if self.initial_url.is_empty() {
                        return Ok((Vec::new(), None));
                    }
                    &self.initial_url
                }
            };
            let resp = self
                .client
                .request_get(url)
                .await
                .map_err(|e| e.to_string())?;
            let page: UserResponse = resp.json().await.map_err(|e| e.to_string())?;
            let users: Vec<User> = if !page.user_previews.is_empty() {
                page.user_previews
                    .into_iter()
                    .map(|p| {
                        let mut user = p.user;
                        let mut thumbs = Vec::new();
                        for illust in &p.illusts {
                            if let Some(thumb) = illust
                                .image_urls
                                .square_medium
                                .as_ref()
                                .or(illust.image_urls.medium.as_ref())
                                .or(illust.image_urls.large.as_ref())
                            {
                                thumbs.push(thumb.clone());
                                if thumbs.len() >= 3 {
                                    break;
                                }
                            }
                        }
                        if thumbs.len() < 3 {
                            for novel in &p.novels {
                                if let Some(thumb) = novel
                                    .image_urls
                                    .square_medium
                                    .as_ref()
                                    .or(novel.image_urls.medium.as_ref())
                                    .or(novel.image_urls.large.as_ref())
                                {
                                    thumbs.push(thumb.clone());
                                    if thumbs.len() >= 3 {
                                        break;
                                    }
                                }
                            }
                        }
                        user.sample_work_thumbnails = thumbs;
                        user
                    })
                    .collect()
            } else {
                page.users
            };
            Ok((users, page.next_url))
        })
    }
}

struct SeriesPageFetcher {
    client: MakoClient,
    initial_url: String,
}

impl PageFetcher<Series> for SeriesPageFetcher {
    fn fetch_page<'a>(
        &'a self,
        next_url: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = PageFetchResult<Series>> + Send + 'a>> {
        Box::pin(async move {
            let url = match next_url {
                Some(u) => u,
                None => {
                    if self.initial_url.is_empty() {
                        return Ok((Vec::new(), None));
                    }
                    &self.initial_url
                }
            };
            let resp = self
                .client
                .request_get(url)
                .await
                .map_err(|e| e.to_string())?;
            let page: SeriesResponse = resp.json().await.map_err(|e| e.to_string())?;
            Ok((page.series, page.next_url))
        })
    }
}

struct SpotlightPageFetcher {
    client: MakoClient,
    initial_url: String,
}

impl PageFetcher<SpotlightArticle> for SpotlightPageFetcher {
    fn fetch_page<'a>(
        &'a self,
        next_url: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = PageFetchResult<SpotlightArticle>> + Send + 'a>> {
        Box::pin(async move {
            let url = match next_url {
                Some(u) => u,
                None => {
                    if self.initial_url.is_empty() {
                        return Ok((Vec::new(), None));
                    }
                    &self.initial_url
                }
            };
            let resp = self
                .client
                .request_get(url)
                .await
                .map_err(|e| e.to_string())?;
            let page: SpotlightResponse = resp.json().await.map_err(|e| e.to_string())?;
            Ok((page.spotlight_articles, page.next_url))
        })
    }
}

struct CommentPageFetcher {
    client: MakoClient,
    initial_url: String,
}

impl PageFetcher<CommentRecord> for CommentPageFetcher {
    fn fetch_page<'a>(
        &'a self,
        next_url: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = PageFetchResult<CommentRecord>> + Send + 'a>> {
        Box::pin(async move {
            let url = match next_url {
                Some(u) => u,
                None => {
                    if self.initial_url.is_empty() {
                        return Ok((Vec::new(), None));
                    }
                    &self.initial_url
                }
            };
            let resp = self
                .client
                .request_get(url)
                .await
                .map_err(|e| e.to_string())?;
            let page: CommentsResponse = resp.json().await.map_err(|e| e.to_string())?;
            Ok((page.comments, page.next_url))
        })
    }
}

pub fn extract_novel_json_from_html(html: &str) -> Option<String> {
    let patterns = ["\"novel\":", "novel:", "{\"id\":", "\"seriesNavigation\":"];
    for pattern in patterns {
        if let Some(pos) = html.find(pattern) {
            let slice = &html[pos..];
            if let Some(brace_rel) = slice.find('{') {
                let start_idx = pos + brace_rel;
                let mut depth = 0;
                let mut in_str = false;
                let mut escape = false;
                for (i, ch) in html[start_idx..].char_indices() {
                    if escape {
                        escape = false;
                        continue;
                    }
                    if ch == '\\' && in_str {
                        escape = true;
                        continue;
                    }
                    if ch == '"' {
                        in_str = !in_str;
                        continue;
                    }
                    if !in_str {
                        if ch == '{' {
                            depth += 1;
                        } else if ch == '}' {
                            depth -= 1;
                            if depth == 0 {
                                let end_idx = start_idx + i + 1;
                                return Some(html[start_idx..end_idx].to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    None
}
