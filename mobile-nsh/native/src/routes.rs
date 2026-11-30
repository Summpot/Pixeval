use crate::accounts::profile::AccountRequest;
use nsh_core::prelude::*;
use pixeval_mako::{Series, User};
use pixeval_native::app::api::deeplink::{MobileDestination, mobile_destination};
use std::io::{ErrorKind, Read};
use std::path::Path;
#[cfg(any(test, target_os = "ios"))]
mod inbox;
#[cfg(target_os = "ios")]
mod share_notification;

pub(super) fn share_root() -> Option<std::path::PathBuf> {
    #[cfg(target_os = "ios")]
    {
        use objc2_foundation::{NSFileManager, NSString};
        let group = NSString::from_str("group.io.github.pixeval.nativeshell.share");
        let url = NSFileManager::defaultManager().containerURLForSecurityApplicationGroupIdentifier(&group)?;
        Some(std::path::PathBuf::from(url.path()?.to_string()))
    }
    #[cfg(not(target_os = "ios"))]
    { data_dir() }
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct LinkTarget {
    pub kind: String,
    pub id: String,
}

impl From<MobileDestination> for LinkTarget {
    fn from(dest: MobileDestination) -> Self {
        use MobileDestination::*;
        let (kind, id) = match dest {
            Artwork(id) => ("artwork", id),
            Novel(id) => ("novel", id),
            User(id) => ("user", id),
            MangaSeries(id) => ("manga-series", id),
            NovelSeries(id) => ("novel-series", id),
        };
        Self {
            kind: kind.into(),
            id: id.to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct RelatedLink {
    pub title: String,
    pub target: LinkTarget,
}

#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct LinkDetail {
    pub title: String,
    pub download_pages: Option<u32>,
    pub watched: Option<bool>,
    pub about: Option<String>,
    pub summary: String,
    pub tags: Vec<String>,
    pub links: Vec<RelatedLink>,
    pub storage_error: Option<String>,
}

async fn record(request: &AccountRequest, work: pixeval_mako::WorkEntry) -> Option<String> {
    request
        .local(move |session| session.record_browse(work))
        .await
        .err()
        .map(|_| nsh_core::t!("links.HistoryError"))
}

fn author_link(user: User) -> RelatedLink {
    RelatedLink {
        title: nsh_core::t!("links.Author", name = user.name),
        target: MobileDestination::User(user.id).into(),
    }
}

fn work_links(user: User, series: Option<Series>, novel: bool) -> Vec<RelatedLink> {
    let mut links = vec![author_link(user)];
    if let Some(series) = series.filter(|s| s.id > 0) {
        let target = if novel {
            MobileDestination::NovelSeries(series.id)
        } else {
            MobileDestination::MangaSeries(series.id)
        };
        links.push(RelatedLink {
            title: nsh_core::t!("links.Series", name = series.title),
            target: target.into(),
        });
    }
    links
}

/// Resolves pasted Pixiv links and loads details under the originating account.
#[module]
pub struct PixivLinks;

pub(super) fn share_key(key: &str) -> bool {
    key.len() == 36 && key.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

fn take_shared_text(root: &Path, key: &str) -> Result<Option<LinkTarget>, String> {
    if !share_key(key) {
        return Err("分享的文本中没有可打开的 Pixiv 链接".into());
    }
    let file = root.join("pending-text-shares").join(key);
    let input = match std::fs::File::open(&file) {
        Ok(input) => input,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("无法读取分享的文本".into()),
    };
    let mut text = String::new();
    let read = input.take(32 * 1024 + 1).read_to_string(&mut text);
    match std::fs::remove_file(&file) {
        Ok(()) => (),
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("无法完成分享交接".into()),
    }
    read.map_err(|_| "无法读取分享的文本")?;
    pixeval_native::app::api::deeplink::shared_text_destination(&text)
        .map(|dest| Some(dest.into()))
        .ok_or_else(|| "分享的文本中没有可打开的 Pixiv 链接".into())
}

#[module]
impl PixivLinks {
    /// Wakes a foreground iOS window when the share extension has committed a new attachment.
    pub fn observe_shares(listener: Callback<bool>, cx: CallCx<'_>) -> Stop {
        #[cfg(target_os = "ios")]
        { share_notification::observe(listener, cx) }
        #[cfg(not(target_os = "ios"))]
        { let _ = (listener, cx); Stop::new(|| {}) }
    }
    /// Oldest unread iOS extension handoff. Reading the route does not consume the file.
    pub async fn pending_share() -> Result<Option<String>, String> {
        #[cfg(target_os = "ios")]
        {
            let root = share_root().ok_or("无法访问分享目录")?;
            blocking(move || inbox::next(&root)).await.map_err(|e| e.to_string())?
        }
        #[cfg(not(target_os = "ios"))]
        { Ok(None) }
    }
    /// Consumes one system text handoff, or parses a normal inbound app URI.
    pub async fn from_system(url: String) -> Result<Option<LinkTarget>, String> {
        if let Some(key) = url.strip_prefix("pixeval://shared-text/") {
            let root = share_root().ok_or("无法读取分享的文本")?;
            let key = key.to_owned();
            return blocking(move || take_shared_text(&root, &key))
                .await
                .map_err(|_| "无法读取分享的文本")?;
        }
        Self::parse(url).await.map(Some)
    }
    /// Parses a URL locally. No network request or browser launch occurs.
    pub async fn parse(input: String) -> Result<LinkTarget, String> {
        mobile_destination(&input)
            .map(Into::into)
            .ok_or_else(|| nsh_core::t!("links.Invalid"))
    }

    /// Loads the specific linked item. Keep identifiers as strings over JS so
    /// all supported i64 values round-trip without losing precision.
    pub async fn detail(uid: String, target: LinkTarget) -> Result<LinkDetail, String> {
        let id: i64 = target
            .id
            .parse()
            .ok()
            .filter(|id| *id > 0)
            .ok_or_else(|| nsh_core::t!("links.InvalidId"))?;
        let request = AccountRequest::start(&uid).await?;
        let client = &request.client;
        let unexpected = || nsh_core::t!("links.WrongId");
        Ok(match target.kind.as_str() {
            "artwork" => {
                let item = request.complete(client.get_illustration(id)).await?;
                if item.id != id {
                    return Err(unexpected());
                }
                LinkDetail {
                    about: None,
                    watched: None,
                    storage_error: record(
                        &request,
                        pixeval_mako::WorkEntry::Illust {
                            illustration: item.clone(),
                        },
                    )
                    .await,
                    download_pages: (!item.illust_type.is_ugoira() && item.meta_pages.len() > 1)
                        .then_some(item.meta_pages.len() as u32),
                    title: item.title,
                    summary: nsh_core::t!("links.ArtworkStats", pages = item.page_count, width = item.width, height = item.height, views = item.total_view),
                    tags: item.tags.into_iter().map(|t| t.name).collect(),
                    links: work_links(item.user, item.series, false),
                }
            }
            "novel" => {
                let item = request.complete(client.get_novel(id)).await?;
                if item.id != id {
                    return Err(unexpected());
                }
                LinkDetail {
                    about: None,
                    watched: None,
                    storage_error: record(
                        &request,
                        pixeval_mako::WorkEntry::NovelWork {
                            novel: item.clone(),
                        },
                    )
                    .await,
                    download_pages: None,
                    title: item.title,
                    summary: nsh_core::t!("links.NovelStats", length = item.text_length, views = item.total_view),
                    tags: item.tags.into_iter().map(|t| t.name).collect(),
                    links: work_links(item.user, item.series, true),
                }
            }
            "user" => {
                let item = request.complete(client.get_user_detail(id)).await?;
                let info = crate::accounts::profile::profile(id, item)?;
                let stats = info
                    .stats
                    .into_iter()
                    .map(|s| format!("{} · {}", nsh_core::t!(&s.label), s.value))
                    .collect::<Vec<_>>();
                LinkDetail {
                    storage_error: None,
                    title: info.name,
                    download_pages: None,
                    watched: None,
                    about: info.about,
                    summary: std::iter::once(format!("@{}", info.handle))
                        .chain(info.region)
                        .chain(stats)
                        .collect::<Vec<_>>()
                        .join("\n"),
                    tags: Vec::new(),
                    links: Vec::new(),
                }
            }
            "manga-series" | "novel-series" => {
                let novel = target.kind == "novel-series";
                let item = request
                    .complete(client.get_work_series_detail(novel, id))
                    .await?;
                if item.detail.id != id {
                    return Err(unexpected());
                }
                let mut links: Vec<_> = item.detail.user.map(author_link).into_iter().collect();
                if let Some(latest) = item.detail.latest_content_id.filter(|id| *id > 0) {
                    links.push(RelatedLink {
                        title: nsh_core::t!("links.Latest"),
                        target: if novel {
                            MobileDestination::Novel(latest)
                        } else {
                            MobileDestination::Artwork(latest)
                        }
                        .into(),
                    });
                }
                if let Some(first) = item.first_work_id.filter(|id| *id > 0) {
                    links.push(RelatedLink {
                        title: item.first_work_title.unwrap_or_else(|| nsh_core::t!("links.First")),
                        target: if novel {
                            MobileDestination::Novel(first)
                        } else {
                            MobileDestination::Artwork(first)
                        }
                        .into(),
                    });
                }
                LinkDetail {
                    storage_error: None,
                    about: None,
                    title: item.detail.title,
                    download_pages: None,
                    watched: Some(item.detail.watchlist_added),
                    summary: nsh_core::t!("links.Works", count = item.total_works_count),
                    tags: Vec::new(),
                    links,
                }
            }
            _ => return Err(nsh_core::t!("links.Unsupported")),
        })
    }
}

#[cfg(test)]
#[test]
fn text_share_is_bounded_and_consumed_once() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("pending-text-shares");
    std::fs::create_dir(&dir).unwrap();
    let key = "c1350603-2a34-4bba-811c-558289097266";
    let file = dir.join(key);
    std::fs::write(
        &file,
        "投稿标题 #pixiv\nhttps://www.pixiv.net/novel/series/91",
    )
    .unwrap();
    let dest = take_shared_text(root.path(), key).unwrap().unwrap();
    assert_eq!(
        (dest.kind.as_str(), dest.id.as_str()),
        ("novel-series", "91")
    );
    assert!(take_shared_text(root.path(), key).unwrap().is_none());
    std::fs::write(&file, "a".repeat(33 * 1024)).unwrap();
    assert!(take_shared_text(root.path(), key).is_err());
    assert!(!file.exists());
    assert!(take_shared_text(root.path(), "../outside").is_err());
}
