use super::{LinkTarget, RelatedLink};
use crate::accounts::profile::{ProfileStat, profile};
use crate::discovery::{avatar_url, first_preview_url};
use nsh_base::text_view::Parser;
use nsh_core::prelude::*;
use pixeval_mako::{
    Illustration, ImageUrls, Novel, Series, SingleUserResponse, Tag, User, WorkSeriesDetailResult,
};
use pixeval_native::app::api::deeplink::MobileDestination;

#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct TagTranslation {
    pub name: String,
    pub translation: String,
}

#[derive(Debug, Default, Clone, PartialEq, JsObject)]
pub struct LinkDetail {
    pub title: String,
    pub download_pages: Option<u32>,
    pub watched: Option<bool>,
    pub about: Option<String>,
    pub summary: String,
    pub tags: Vec<String>,
    pub links: Vec<RelatedLink>,
    pub storage_error: Option<String>,

    pub cover: Option<String>,
    /// Width divided by height when the response contains both dimensions.
    pub aspect_ratio: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub text_length: Option<u32>,
    pub author_id: Option<String>,
    pub author_name: Option<String>,
    pub author_avatar: Option<String>,
    pub page_count: Option<u32>,
    #[prop(default)]
    pub is_ugoira: bool,
    #[prop(default)]
    pub is_ai: bool,
    /// Decimal strings keep even i64-range counters exact in JavaScript.
    pub total_bookmarks: Option<String>,
    pub total_view: Option<String>,
    pub create_date: Option<String>,
    pub caption: Option<String>,
    pub bookmarked: Option<bool>,
    #[prop(default)]
    pub tag_translations: Vec<TagTranslation>,
    pub avatar: Option<String>,
    pub background: Option<String>,
    pub handle: Option<String>,
    pub region: Option<String>,
    #[prop(default)]
    pub stats: Vec<ProfileStat>,
    pub followed: Option<bool>,
    pub total_count: Option<u32>,
}

fn nonempty(s: &str) -> Option<String> {
    let text = s.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn caption(s: &str) -> Option<String> {
    if !s.contains(['<', '&']) {
        return nonempty(s);
    }
    nonempty(&Parser::new().html(s).plain_text())
}

fn positive(n: i32) -> Option<u32> {
    (n > 0).then_some(n as u32)
}

fn cover(urls: &ImageUrls) -> Option<String> {
    first_preview_url([
        urls.large.as_deref(),
        urls.medium.as_deref(),
        urls.square_medium.as_deref(),
    ])
}

impl LinkDetail {
    fn author(&mut self, user: &User) {
        self.author_name = nonempty(&user.name);
        self.author_avatar = avatar_url(&user.profile_image_urls);
        if user.id > 0 {
            self.author_id = Some(user.id.to_string());
            self.links.push(RelatedLink {
                title: nsh_core::t!("links.Author", name = user.name),
                target: MobileDestination::User(user.id).into(),
            });
        }
    }

    fn work(&mut self, user: &User, tags: &[Tag], series: Option<&Series>, novel: bool) {
        self.author(user);
        self.followed = Some(user.is_followed);
        self.tags = tags.iter().map(|tag| tag.name.clone()).collect();
        self.tag_translations = tags
            .iter()
            .filter_map(|tag| {
                Some(TagTranslation {
                    name: tag.name.clone(),
                    translation: nonempty(tag.translated_name.as_deref()?)?,
                })
            })
            .collect();
        if let Some(series) = series.filter(|series| series.id > 0) {
            self.links.push(RelatedLink {
                title: nsh_core::t!("links.Series", name = series.title),
                target: if novel {
                    MobileDestination::NovelSeries(series.id)
                } else {
                    MobileDestination::MangaSeries(series.id)
                }
                .into(),
            });
        }
    }

    pub(crate) fn artwork(item: &Illustration) -> Self {
        let width = positive(item.width);
        let height = positive(item.height);
        let pages = u32::try_from(item.meta_pages.len()).unwrap_or(u32::MAX);
        let is_ugoira = item.illust_type.is_ugoira();
        let mut out = Self {
            title: item.title.clone(),
            summary: nsh_core::t!(
                "links.ArtworkStats",
                pages = item.page_count,
                width = item.width,
                height = item.height,
                views = item.total_view
            ),
            download_pages: (!is_ugoira && pages > 1).then_some(pages),
            cover: cover(&item.image_urls),
            aspect_ratio: width.zip(height).map(|(w, h)| f64::from(w) / f64::from(h)),
            width,
            height,
            page_count: positive(item.page_count).max((pages > 0).then_some(pages)),
            is_ugoira,
            is_ai: item.illust_ai_type == 2,
            bookmarked: Some(item.is_bookmarked),
            total_bookmarks: (item.total_bookmarks >= 0).then(|| item.total_bookmarks.to_string()),
            total_view: (item.total_view >= 0).then(|| item.total_view.to_string()),
            caption: caption(&item.caption),
            create_date: nonempty(&item.create_date),
            ..Self::default()
        };
        out.work(&item.user, &item.tags, item.series.as_ref(), false);
        out
    }

    pub(crate) fn novel(item: &Novel) -> Self {
        let mut out = Self {
            title: item.title.clone(),
            summary: nsh_core::t!(
                "links.NovelStats",
                length = item.text_length,
                views = item.total_view
            ),
            cover: cover(&item.image_urls),
            page_count: positive(item.page_count),
            text_length: u32::try_from(item.text_length).ok(),
            is_ai: item.novel_ai_type == 2,
            bookmarked: Some(item.is_bookmarked),
            total_bookmarks: (item.total_bookmarks >= 0).then(|| item.total_bookmarks.to_string()),
            total_view: (item.total_view >= 0).then(|| item.total_view.to_string()),
            caption: caption(&item.caption),
            create_date: nonempty(&item.create_date),
            ..Self::default()
        };
        out.work(&item.user, &item.tags, item.series.as_ref(), true);
        out
    }

    pub(crate) fn user(id: i64, item: SingleUserResponse) -> Result<Self, String> {
        let background = first_preview_url([item.profile.background_image_url.as_deref()]);
        let followed = item.user.is_followed;
        let total_count = [
            item.profile.total_illusts,
            item.profile.total_manga,
            item.profile.total_novels,
        ]
        .into_iter()
        .try_fold(0u32, |sum, n| sum.checked_add(u32::try_from(n?).ok()?));
        let info = profile(id, item)?;
        let stats: Vec<_> = info
            .stats
            .into_iter()
            .map(|stat| ProfileStat {
                label: nsh_core::t!(&stat.label),
                value: stat.value,
            })
            .collect();
        let summary = std::iter::once(format!("@{}", info.handle))
            .chain(info.region.iter().cloned())
            .chain(
                stats
                    .iter()
                    .map(|stat| format!("{} · {}", stat.label, stat.value)),
            )
            .collect::<Vec<_>>()
            .join("\n");
        Ok(Self {
            title: info.name,
            summary,
            stats,
            avatar: info.avatar,
            background,
            handle: nonempty(&info.handle),
            region: info.region,
            followed: Some(followed),
            total_count,
            caption: info.about.as_deref().and_then(caption),
            about: info.about,
            ..Self::default()
        })
    }

    pub(crate) fn series(item: &WorkSeriesDetailResult, novel: bool) -> Self {
        let series = &item.detail;
        let total_count = series
            .published_content_count
            .or((item.total_works_count > 0).then_some(item.total_works_count))
            .and_then(|n| u32::try_from(n).ok());
        let mut out = Self {
            title: series.title.clone(),
            watched: Some(series.watchlist_added),
            followed: Some(series.watchlist_added),
            summary: nsh_core::t!("links.Works", count = item.total_works_count),
            total_count,
            stats: total_count
                .into_iter()
                .map(|count| ProfileStat {
                    label: if novel {
                        nsh_core::t!("search.Novel")
                    } else {
                        nsh_core::t!("search.Manga")
                    },
                    value: count.to_string(),
                })
                .collect(),
            create_date: series
                .last_published_content_datetime
                .as_deref()
                .and_then(nonempty),
            cover: first_preview_url([series.cover_url.as_deref()]),
            caption: series.mask_text.as_deref().and_then(caption),
            ..Self::default()
        };
        if let Some(user) = &series.user {
            out.author(user);
            out.avatar = out.author_avatar.clone();
            out.handle = nonempty(&user.account);
        }
        let target = |id| -> LinkTarget {
            if novel {
                MobileDestination::Novel(id)
            } else {
                MobileDestination::Artwork(id)
            }
            .into()
        };
        if let Some(id) = series.latest_content_id.filter(|id| *id > 0) {
            out.links.push(RelatedLink {
                title: nsh_core::t!("links.Latest"),
                target: target(id),
            });
        }
        if let Some(id) = item.first_work_id.filter(|id| *id > 0) {
            out.links.push(RelatedLink {
                title: item
                    .first_work_title
                    .clone()
                    .unwrap_or_else(|| nsh_core::t!("links.First")),
                target: target(id),
            });
        }
        out
    }
}

#[cfg(test)]
mod tests;
