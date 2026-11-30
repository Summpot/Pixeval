use crate::accounts::profile::AccountRequest;
use nsh_core::prelude::*;
use pixeval_mako::{Series, User};
use pixeval_native::app::api::deeplink::{MobileDestination, mobile_destination};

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
    pub summary: String,
    pub tags: Vec<String>,
    pub links: Vec<RelatedLink>,
}

fn author_link(user: User) -> RelatedLink {
    RelatedLink {
        title: format!("作者 · {}", user.name),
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
            title: format!("系列 · {}", series.title),
            target: target.into(),
        });
    }
    links
}

/// Resolves pasted Pixiv links and loads details under the originating account.
#[module]
pub struct PixivLinks;

#[module]
impl PixivLinks {
    /// Parses a URL locally. No network request or browser launch occurs.
    pub async fn parse(input: String) -> Result<LinkTarget, String> {
        mobile_destination(&input)
            .map(Into::into)
            .ok_or_else(|| "无法识别此 Pixiv 作品、用户或系列链接".into())
    }

    /// Loads the specific linked item. Keep identifiers as strings over JS so
    /// all supported i64 values round-trip without losing precision.
    pub async fn detail(uid: String, target: LinkTarget) -> Result<LinkDetail, String> {
        let id: i64 = target
            .id
            .parse()
            .ok()
            .filter(|id| *id > 0)
            .ok_or("无效的 Pixiv ID")?;
        let request = AccountRequest::start(&uid).await?;
        let client = &request.client;
        let unexpected = "Pixiv 返回了其他条目的详情";
        Ok(match target.kind.as_str() {
            "artwork" => {
                let item = request.complete(client.get_illustration(id)).await?;
                if item.id != id {
                    return Err(unexpected.into());
                }
                LinkDetail {
                    title: item.title,
                    summary: format!(
                        "{} 页 · {} × {} · {} 次浏览",
                        item.page_count, item.width, item.height, item.total_view
                    ),
                    tags: item.tags.into_iter().map(|t| t.name).collect(),
                    links: work_links(item.user, item.series, false),
                }
            }
            "novel" => {
                let item = request.complete(client.get_novel(id)).await?;
                if item.id != id {
                    return Err(unexpected.into());
                }
                LinkDetail {
                    title: item.title,
                    summary: format!("{} 字 · {} 次浏览", item.text_length, item.total_view),
                    tags: item.tags.into_iter().map(|t| t.name).collect(),
                    links: work_links(item.user, item.series, true),
                }
            }
            "user" => {
                let item = request.complete(client.get_user_detail(id)).await?;
                if item.user.id != id {
                    return Err(unexpected.into());
                }
                LinkDetail {
                    title: item.user.name,
                    summary: format!(
                        "@{}\n{}",
                        item.user.account,
                        item.user.comment.unwrap_or_default()
                    ),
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
                    return Err(unexpected.into());
                }
                let mut links: Vec<_> = item.detail.user.map(author_link).into_iter().collect();
                if let Some(first) = item.first_work_id.filter(|id| *id > 0) {
                    links.push(RelatedLink {
                        title: item.first_work_title.unwrap_or_else(|| "第一部作品".into()),
                        target: if novel {
                            MobileDestination::Novel(first)
                        } else {
                            MobileDestination::Artwork(first)
                        }
                        .into(),
                    });
                }
                LinkDetail {
                    title: item.detail.title,
                    summary: format!("{} 部作品", item.total_works_count),
                    tags: Vec::new(),
                    links,
                }
            }
            _ => return Err("不支持的链接类型".into()),
        })
    }
}
