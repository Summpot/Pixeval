use crate::accounts::{epoch, profile::AccountRequest};
use nsh_core::prelude::*;
use pixeval_mako::{
    ImageUrls, MakoClient, PrivacyRestrict, ProfileImageUrls, QueryDate, RankMode, SafeRatingKind,
    WorkEntry, WorkFeed, WorkKind,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
mod filters;
#[cfg(test)]
mod feed_tests;

pub(super) fn validate_saved_expression(text:&str)->Result<(),String>{
    filters::Index::default().validate(text)
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct FeedOptions {
    pub source: String,
    pub kind: String,
    pub rank: String,
    pub date: String,
    pub private: bool,
    pub bookmark_tag: String,
}

#[derive(Clone, Debug, Default, PartialEq, JsObject)]
pub struct DiscoveryCard {
    pub animated: bool,
    pub id: String,
    pub article: Option<String>,
    pub kind: String,
    pub title: String,
    pub author: String,
    pub cover: Option<String>,
    pub ratio: f64,
    pub bookmarks: f64,
    pub published: String,
    /// Number of known pages, or zero when the source omits this information.
    #[prop(default)]
    pub page_count: u32,
    pub author_avatar: Option<String>,
    #[prop(default)]
    pub bookmarked: bool,
    #[prop(default)]
    pub is_r18: bool,
    #[prop(default)]
    pub is_ai: bool,
}

#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct DiscoveryPage {
    pub items: Vec<DiscoveryCard>,
    pub exhausted: bool,
}

pub(super) fn card(entry: WorkEntry) -> DiscoveryCard {
    match entry {
        WorkEntry::Illust { illustration: work } => {
            let rating = pixeval_mako::safe_rating_kind(
                work.x_restrict,
                work.restriction_attributes.as_deref(),
                work.sanity_level,
            );
            DiscoveryCard {
                id: work.id.to_string(),
                kind: "artwork".into(),
                animated: work.illust_type.is_ugoira(),
                title: work.title,
                author_avatar: avatar_url(&work.user.profile_image_urls),
                author: work.user.name,
                cover: thumbnail_url(&work.image_urls),
                ratio: if work.width > 0 && work.height > 0 {
                    f64::from(work.height) / f64::from(work.width)
                } else {
                    1.0
                },
                bookmarks: work.total_bookmarks as f64,
                published: work.create_date,
                page_count: (work.page_count.max(0) as u32)
                    .max(u32::try_from(work.meta_pages.len()).unwrap_or(u32::MAX)),
                bookmarked: work.is_bookmarked,
                is_r18: matches!(rating, SafeRatingKind::Explicit | SafeRatingKind::Guro),
                is_ai: work.illust_ai_type == 2,
                article: None,
            }
        }
        WorkEntry::NovelWork { novel: work } => DiscoveryCard {
            id: work.id.to_string(),
            kind: "novel".into(),
            title: work.title,
            author_avatar: avatar_url(&work.user.profile_image_urls),
            author: work.user.name,
            cover: thumbnail_url(&work.image_urls),
            ratio: 1.4,
            bookmarks: work.total_bookmarks as f64,
            published: work.create_date,
            page_count: work.page_count.max(0) as u32,
            bookmarked: work.is_bookmarked,
            is_r18: work.x_restrict.is_r18(),
            is_ai: work.novel_ai_type == 2,
            ..Default::default()
        },
    }
}

pub(super) fn first_preview_url<'a>(
    candidates: impl IntoIterator<Item = Option<&'a str>>,
) -> Option<String> {
    candidates
        .into_iter()
        .flatten()
        .find(|url| preview_url(url))
        .map(str::to_owned)
}

fn thumbnail_url(urls: &ImageUrls) -> Option<String> {
    first_preview_url([
        urls.medium.as_deref(),
        urls.square_medium.as_deref(),
        urls.large.as_deref(),
    ])
}

pub(super) fn avatar_url(urls: &ProfileImageUrls) -> Option<String> {
    first_preview_url([
        urls.medium.as_deref(),
        urls.px_170x170.as_deref(),
        urls.px_50x50.as_deref(),
        urls.px_16x16.as_deref(),
    ])
}

pub(super) fn preview_url(url: &str) -> bool {
    url.starts_with("https://i.pximg.net/") || url.starts_with("https://s.pximg.net/")
}

fn article_url(url: &str, id: i64) -> Option<String> {
    let path = url
        .strip_prefix("https://www.pixivision.net/")?
        .split(['?', '#'])
        .next()?;
    let mut segments = path.trim_end_matches('/').rsplit('/');
    let article = segments.next()?.parse::<i64>().ok()?;
    if article != id || id <= 0 || segments.next()? != "a" {
        return None;
    }
    let language = segments.next()?;
    if !(2..=8).contains(&language.len())
        || !language
            .bytes()
            .all(|b| b.is_ascii_alphabetic() || b == b'-')
        || segments.next().is_some()
    {
        return None;
    }
    Some(format!("https://www.pixivision.net/{language}/a/{id}"))
}

#[cfg(test)]
#[test]
fn spotlight_links_match_the_listed_article_and_origin() {
    assert_eq!(
        article_url("https://www.pixivision.net/zh/a/42?ref=app", 42).as_deref(),
        Some("https://www.pixivision.net/zh/a/42")
    );
    for url in [
        "https://www.pixivision.net.evil.test/zh/a/42",
        "https://www.pixivision.net/zh/a/24",
        "https://www.pixivision.net/a/../zh/a/42",
    ] {
        assert!(article_url(url, 42).is_none());
    }
}

fn kind(value: &str) -> Result<WorkKind, String> {
    match value {
        "illust" => Ok(WorkKind::Illustration),
        "manga" => Ok(WorkKind::Manga),
        "novel" => Ok(WorkKind::Novel),
        _ => Err("未知作品类型".into()),
    }
}

fn ranking_date(value: &str, maximum: &str) -> Result<Option<QueryDate>, String> {
    if value.is_empty() {
        return Ok(None);
    }
    let date = QueryDate::parse_iso(value).ok_or("请输入有效的日期（YYYY-MM-DD）")?;
    if value > maximum {
        return Err(format!("榜单最晚可选 {maximum}"));
    }
    Ok(Some(date))
}

fn open_feed(client: &MakoClient, owner: i64, input: FeedOptions) -> Result<Arc<WorkFeed>, String> {
    let kind = kind(&input.kind)?;
    let privacy = if input.private {
        PrivacyRestrict::Private
    } else {
        PrivacyRestrict::Public
    };
    Ok(match input.source.as_str() {
        "recommend" => client.work_recommended_unified(kind),
        "new" => client.work_new_unified(kind),
        "following" => client.work_following_unified(kind.into(), privacy),
        "bookmarks" => client.work_bookmarks_unified(
            kind.into(),
            owner,
            privacy,
            (!input.bookmark_tag.is_empty()).then_some(input.bookmark_tag),
        ),
        "mypixiv" => client.work_mypixiv_unified(kind.into()),
        "ranking" => {
            let mode = RankMode::supported_for(kind.into())
                .into_iter()
                .find(|v| v.as_str() == input.rank)
                .ok_or("此类型不支持所选榜单")?;
            let date = ranking_date(&input.date, &client.ranking_max_date())?
                .or_else(|| Some(client.ranking_max_query_date()));
            client
                .work_ranking_unified(kind.into(), mode, date)
                .map_err(|_| "无效的榜单参数")?
        }
        _ => return Err("未知作品流".into()),
    })
}

fn user_card(user: pixeval_mako::User) -> DiscoveryCard {
    let avatar = avatar_url(&user.profile_image_urls);
    DiscoveryCard {
        ratio: 1.0,
        id: user.id.to_string(),
        kind: "user".into(),
        title: user.name,
        author: user.account,
        cover: avatar.clone(),
        author_avatar: avatar,
        ..Default::default()
    }
}

pub(super) enum SingleItem {
    Work(WorkEntry),
    User(pixeval_mako::User),
}

pub(super) enum Results {
    Single(Mutex<Option<SingleItem>>),
    Spotlight(Arc<pixeval_mako::SpotlightFeed>),
    Works(Arc<WorkFeed>),
    Users(Arc<pixeval_mako::UserFeed>),
    Series(Arc<pixeval_mako::SeriesFeed>, bool),
}

impl Results {
    fn cancel(&self) {
        match self {
            Self::Single(_) => {}
            Self::Spotlight(feed) => feed.cancel(),
            Self::Works(feed) => feed.cancel(),
            Self::Users(feed) => feed.cancel(),
            Self::Series(feed, _) => feed.cancel(),
        }
    }

    async fn next(
        &self,
        index: &Mutex<filters::Index>,
    ) -> Result<DiscoveryPage, pixeval_mako::MakoError> {
        Ok(match self {
            Self::Single(item) => {
                let item = item.lock().unwrap().take().map(|item| match item {
                    SingleItem::Work(work) => {
                        index.lock().unwrap().extend(std::slice::from_ref(&work));
                        card(work)
                    }
                    SingleItem::User(user) => {
                        index
                            .lock()
                            .unwrap()
                            .owners
                            .insert(format!("user:{}", user.id), user.id);
                        user_card(user)
                    }
                });
                DiscoveryPage {
                    items: item.into_iter().collect(),
                    exhausted: true,
                }
            }
            Self::Spotlight(feed) => {
                let page = feed.next_page_once().await?;
                DiscoveryPage {
                    items: page
                        .items
                        .into_iter()
                        .map(|a| DiscoveryCard {
                            id: a.id.to_string(),
                            kind: "spotlight".into(),
                            ratio: 0.65,
                            published: a.publish_date.clone(),
                            article: article_url(&a.article_url, a.id),
                            title: a.title,
                            author: [a.subcategory_label, a.publish_date]
                                .into_iter()
                                .filter(|s| !s.is_empty())
                                .collect::<Vec<_>>()
                                .join(" · "),
                            cover: Some(a.thumbnail).filter(|url| preview_url(url)),
                            ..Default::default()
                        })
                        .collect(),
                    exhausted: page.exhausted,
                }
            }
            Self::Series(feed, novel) => {
                let page = feed.next_page_once().await?;
                let kind = if *novel {
                    "novel-series"
                } else {
                    "manga-series"
                };
                index.lock().unwrap().owners.extend(
                    page.items
                        .iter()
                        .filter_map(|s| Some((format!("{kind}:{}", s.id), s.user.as_ref()?.id))),
                );
                DiscoveryPage {
                    items: page
                        .items
                        .into_iter()
                        .map(|series| DiscoveryCard {
                            ratio: 1.4,
                            id: series.id.to_string(),
                            kind: kind.into(),
                            title: series.title,
                            author_avatar: series
                                .user
                                .as_ref()
                                .and_then(|user| avatar_url(&user.profile_image_urls)),
                            author: series.user.map(|user| user.name).unwrap_or_default(),
                            cover: series.cover_url.filter(|url| preview_url(url)),
                            ..Default::default()
                        })
                        .collect(),
                    exhausted: page.exhausted,
                }
            }
            Self::Works(feed) => {
                let page = feed.next_page_once().await?;
                index.lock().unwrap().extend(&page.items);
                DiscoveryPage {
                    items: page.items.into_iter().map(card).collect(),
                    exhausted: page.exhausted,
                }
            }
            Self::Users(feed) => {
                let page = feed.next_page_once().await?;
                index
                    .lock()
                    .unwrap()
                    .owners
                    .extend(page.items.iter().map(|u| (format!("user:{}", u.id), u.id)));
                DiscoveryPage {
                    items: page.items.into_iter().map(user_card).collect(),
                    exhausted: page.exhausted,
                }
            }
        })
    }
}

struct Cursor {
    filter: Mutex<filters::Index>,
    generation: u64,
    feed: Results,
    cancelled: tokio::sync::watch::Sender<bool>,
    paging: tokio::sync::Mutex<()>,
}

impl Cursor {
    fn new(generation: u64, feed: Results) -> Self {
        Self {
            filter: Default::default(),
            generation,
            feed,
            cancelled: tokio::sync::watch::channel(false).0,
            paging: Default::default(),
        }
    }

    fn stop(&self) {
        self.cancelled.send_replace(true);
        self.feed.cancel();
    }

    async fn page(&self) -> Result<DiscoveryPage, pixeval_mako::MakoError> {
        let mut stop = self.cancelled.subscribe();
        let closed = || pixeval_mako::MakoError::InvalidParameter {
            message: "作品流已关闭".into(),
        };
        if *stop.borrow() {
            return Err(closed());
        }
        tokio::select! {
            biased;
            _ = stop.changed() => Err(closed()),
            result = async {
                let _guard = self.paging.lock().await;
                self.feed.next(&self.filter).await
            } => result,
        }
    }
}

#[derive(Default)]
struct Registry {
    last: u32,
    feeds: HashMap<u32, Arc<Cursor>>,
}

#[derive(Clone, Default)]
struct Feeds(Arc<Mutex<Registry>>);

pub(super) fn register(feed: Results) -> Result<u32, String> {
    let feeds = global::<Feeds>().get_untracked();
    let mut store = feeds.0.lock().unwrap();
    let id = store.last.checked_add(1).ok_or("请重新启动应用")?;
    store.last = id;
    store.feeds.insert(id, Arc::new(Cursor::new(epoch(), feed)));
    Ok(id)
}

fn cursor(id: u32) -> Result<Arc<Cursor>, String> {
    global::<Feeds>()
        .get_untracked()
        .0
        .lock()
        .unwrap()
        .feeds
        .get(&id)
        .filter(|cursor| cursor.generation == epoch())
        .cloned()
        .ok_or_else(|| "作品流已关闭".into())
}

pub(super) fn reset_account() {
    let feeds = global::<Feeds>().get_untracked();
    for (_, cursor) in feeds.0.lock().unwrap().feeds.drain() {
        cursor.stop();
    }
}

/// Account-scoped, independently cancellable discovery lists.
#[module]
pub struct Discovery;

#[module]
impl Discovery {
    /// Returns ranking modes and the latest permitted date from the shared API.
    pub async fn rank_modes(work_kind: String) -> Result<Vec<String>, String> {
        Ok(RankMode::supported_for(kind(&work_kind)?.into())
            .into_iter()
            .map(|mode| mode.as_str().to_owned())
            .collect())
    }
    /// Returns the latest selectable date for a ranking query.
    pub async fn max_date() -> Result<String, String> {
        pixeval_mako::catalog::ranking_max_date()
            .format()
            .map_err(|_| "无法取得榜单日期".into())
    }
    /// Reads the active profile's default ranking mode for this work type.
    pub async fn default_rank(work_kind: String) -> Result<String, String> {
        let prefs = crate::runtime().await?.preferences();
        Ok(if kind(&work_kind)? == WorkKind::Novel {
            prefs.novel_rank_mode
        } else {
            prefs.illustration_rank_mode
        })
    }

    /// Saves the current selection as the default for this type in the active profile.
    pub async fn save_default_rank(work_kind: String, mode: String) -> Result<(), String> {
        let kind = kind(&work_kind)?;
        let session = crate::runtime().await?;
        blocking(move || {
            session.edit_preferences(|prefs| {
                if kind == WorkKind::Novel {
                    prefs.novel_rank_mode = mode;
                } else {
                    prefs.illustration_rank_mode = mode;
                }
            })
        })
        .await
        .map_err(|error| error.to_string())?
    }

    /// Opens the selected source with an independent page cursor.
    pub async fn open(uid: String, options: FeedOptions) -> Result<u32, String> {
        let request = AccountRequest::start(&uid).await?;
        let feed = open_feed(&request.client, request.uid, options)?;
        register(Results::Works(feed))
    }

    /// Gets all bookmark tags for this work type and visibility.
    pub async fn bookmark_tags(
        uid: String,
        work_kind: String,
        private: bool,
    ) -> Result<Vec<String>, String> {
        let auth = AccountRequest::start(&uid).await?;
        let privacy = if private {
            PrivacyRestrict::Private
        } else {
            PrivacyRestrict::Public
        };
        Ok(auth
            .complete(auth.client.work_bookmark_tags_unified(
                kind(&work_kind)?.into(),
                auth.uid,
                privacy,
            ))
            .await?
            .into_iter()
            .map(|tag| tag.name)
            .filter(|name| !name.is_empty() && name != "未分類")
            .collect())
    }
    /// Reads one page and retains its cursor for retry on failure.
    pub async fn next(uid: String, id: u32) -> Result<DiscoveryPage, String> {
        let request = AccountRequest::start(&uid).await?;
        let feed = cursor(id)?;
        request.complete(feed.page()).await
    }

    /// Analyzes the expression against this feed's authors and tags.
    pub async fn inspect_filter(id: u32, expression: String) -> Result<filters::Analysis, String> {
        let feed = cursor(id)?;
        blocking(move || feed.filter.lock().unwrap().inspect(&expression))
            .await
            .map_err(|e| e.to_string())
    }

    /// Returns hidden work keys for this cursor, applying the active profile's rules.
    pub async fn filter_works(id: u32) -> Result<filters::Applied, String> {
        let feed = cursor(id)?;
        crate::accounts::edit_profile(feed.generation, move |session| {
            feed.filter.lock().unwrap().for_profile(session)
        })
        .await
    }

    /// Saves only valid rules to the same profile that opened the feed.
    pub async fn save_filter(
        id: u32,
        expression: String,
        blocked_tags: Vec<String>,
    ) -> Result<(), String> {
        let feed = cursor(id)?;
        crate::accounts::edit_profile(feed.generation, move |session| {
            feed.filter.lock().unwrap().validate(&expression)?;
            let mut tags = Vec::new();
            for tag in blocked_tags {
                let tag = tag.trim();
                if !tag.is_empty() && !tags.iter().any(|old| old == tag) {
                    tags.push(tag.to_owned());
                }
            }
            session.edit_preferences(|prefs| {
                prefs.work_filter_expression = expression;
                prefs.blocked_tags = tags;
            })
        })
        .await
    }
    /// Cancels in-flight requests and releases the page cursor.
    pub fn close(id: u32, _cx: &mut ModuleCx) {
        let feeds = global::<Feeds>().get_untracked();
        if let Some(cursor) = feeds.0.lock().unwrap().feeds.remove(&id) {
            cursor.stop();
        }
    }
}

pub(super) fn filtered_previews(
    session: &pixeval_native::app::mobile::MobileRuntime,
    entries: Vec<WorkEntry>,
) -> Result<Vec<DiscoveryCard>, String> {
    let mut index = filters::Index::default();
    index.extend(&entries);
    let hidden: std::collections::HashSet<_> =
        index.for_profile(session)?.hidden.into_iter().collect();
    Ok(entries
        .into_iter()
        .map(card)
        .filter(|c| !hidden.contains(&format!("{}:{}", c.kind, c.id)))
        .collect())
}

#[derive(Debug, Clone, PartialEq, Props)]
pub struct DiscoveryCoverProps {
    /// HTTPS address supplied by the work's image metadata.
    pub url: Prop<String>,
    /// Retain up to 1280 pixels on the long edge for the detail cover.
    #[prop(default)]
    pub detail: Prop<bool>,
    /// Leave the caller's avatar initials or placeholder showing on failure.
    #[prop(default)]
    pub quiet: Prop<bool>,
}

/// Displays a gallery-size thumbnail from the active account's image cache.
#[component]
pub fn DiscoveryCover(props: DiscoveryCoverProps) -> impl IntoElement {
    let image_result = resource(
        move || {
            let url = props.url.get();
            Some((global::<crate::Session>().get()?, url, props.detail.get()))
        },
        |(session, url, detail), _| async move {
            if !preview_url(&url) {
                return Err("无预览图".to_owned());
            }
            let bytes = session
                .cache()
                .get_or_fetch(url.clone(), Some("https://www.pixiv.net/".into()), None)
                .await
                .map_err(|_| "无法取得预览图".to_owned())?;
            let _slot = crate::DECODERS
                .acquire()
                .await
                .map_err(|_| "图像解码已停止")?;
            blocking(move || {
                let cache = session.cache();
                let png = if detail {
                    crate::thumbnail::load_at(&cache, &url, crate::thumbnail::DETAIL_EDGE, || Ok(bytes))
                } else {
                    crate::thumbnail::load(&cache, &url, || Ok(bytes))
                }?;
                Ok(crate::png_source(&png))
            })
            .await
            .map_err(|e| e.to_string())?
        },
    );
    dynamic(move || {
        if image_result.loading() {
            return view().into_element();
        }
        match image_result.get() {
            Some(src) => image(src)
                .w_full()
                .h_full()
                .object_fit(ResizeMode::Cover)
                .into_element(),
            None if props.quiet.get() => view().into_element(),
            None => text(nsh_core::t!("gallery.NoPreview")).into_element(),
        }
    })
}

#[cfg(test)]
#[test]
fn ranking_dates_and_work_identity() {
    assert!(ranking_date("2024-02-29", "2024-03-02").unwrap().is_some());
    for invalid in ["2023-02-29", "2024-3-01", "2024-03-03", "2024-03-02-extra"] {
        assert!(ranking_date(invalid, "2024-03-02").is_err());
    }
    let mut novel = pixeval_mako::Novel::default();
    novel.id = 9007199254740993;
    novel.image_urls.medium = Some("https://i.pximg.net.example.org/x".into());
    let c = card(WorkEntry::NovelWork { novel });
    assert_eq!(
        (c.kind.as_str(), c.id.as_str()),
        ("novel", "9007199254740993")
    );
    assert!(c.cover.is_none());
}

#[cfg(test)]
mod cursor_tests {
    use super::*;
    use pixeval_mako::stream::{MakoFeed, PageFetchResult, PageFetcher};
    use std::future::Future;
    use std::pin::Pin;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Default)]
    struct Pages {
        calls: AtomicUsize,
        waiting: tokio::sync::Notify,
    }

    impl PageFetcher<WorkEntry> for Pages {
        fn fetch_page<'a>(
            &'a self,
            url: Option<&'a str>,
        ) -> Pin<Box<dyn Future<Output = PageFetchResult<WorkEntry>> + Send + 'a>> {
            Box::pin(async move {
                let call = self.calls.fetch_add(1, Ordering::SeqCst);
                tokio::task::yield_now().await;
                let (id, next) = match url {
                    Some("first") if call == 0 => return Err("temporary failure".into()),
                    Some("first") => (1, Some("second".into())),
                    Some("second") => (2, None),
                    Some("blocked") => {
                        self.waiting.notify_one();
                        return std::future::pending().await;
                    }
                    _ => panic!("unexpected cursor {url:?}"),
                };
                let novel = pixeval_mako::Novel {
                    id,
                    ..Default::default()
                };
                Ok((vec![WorkEntry::NovelWork { novel }], next))
            })
        }
    }

    fn cursor(pages: Arc<Pages>, first: &str) -> Cursor {
        Cursor::new(
            1,
            Results::Works(Arc::new(WorkFeed::new(Arc::new(MakoFeed::new(
                pages,
                Some(first.into()),
            ))))),
        )
    }

    #[tokio::test]
    async fn retry_and_overlapping_reads_preserve_the_next_url() {
        let pages = Arc::new(Pages::default());
        let cursor = cursor(pages.clone(), "first");
        assert!(cursor.page().await.is_err());
        let (a, b) = tokio::join!(biased; cursor.page(), cursor.page());
        let (a, b) = (a.unwrap(), b.unwrap());
        assert!(!a.exhausted && b.exhausted);
        assert_eq!(a.items[0].id, "1");
        assert_eq!(b.items[0].id, "2");
        assert!(cursor.page().await.unwrap().items.is_empty());
        assert_eq!(pages.calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn closing_an_inflight_feed_releases_current_and_queued_readers() {
        let pages = Arc::new(Pages::default());
        let cursor = cursor(pages.clone(), "blocked");
        let (first, second, ()) = tokio::join!(cursor.page(), cursor.page(), async {
            pages.waiting.notified().await;
            cursor.stop();
        });
        assert!(first.is_err() && second.is_err() && cursor.page().await.is_err());
        assert_eq!(pages.calls.load(Ordering::SeqCst), 1);
    }
}
