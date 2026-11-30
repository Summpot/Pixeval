use crate::accounts::profile::AccountRequest;
use crate::discovery::{DiscoveryCard, Results, card, preview_url, register};
use nsh_core::prelude::*;
use pixeval_mako::{SimpleWorkKind, WorkEntry};

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct SearchTag {
    pub name: String,
    pub translation: Option<String>,
    pub cover: Option<String>,
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct SearchStart {
    pub default_type: String,
    pub pins: Vec<String>,
    pub history: Vec<String>,
}

fn words(input: &str) -> Result<String, String> {
    let word = input.trim();
    if word.is_empty() {
        return Err("请输入搜索词".into());
    }
    Ok(word.to_owned())
}

fn work_type(kind: &str) -> Result<SimpleWorkKind, String> {
    match kind {
        "illust" => Ok(SimpleWorkKind::Illustration),
        "novel" => Ok(SimpleWorkKind::Novel),
        _ => Err("请选择插画或小说".into()),
    }
}

/// Search history and Pixiv lookup for the current profile.
#[module]
pub struct PixivSearch;

#[module]
impl PixivSearch {
    /// Loads pinned tags and matching recent searches, newest first.
    pub async fn local(pattern: String) -> Result<SearchStart, String> {
        let session = crate::runtime().await?;
        blocking(move || {
            let prefs = session.preferences();
            let entries = session
                .storage()
                .history()
                .query_search_history_suggestions(&pattern, 50)
                .map_err(|_| "无法读取搜索历史".to_string())?;
            Ok(SearchStart {
                default_type: prefs.search_default_type,
                pins: prefs.pinned_tags,
                history: entries.into_iter().map(|entry| entry.value).collect(),
            })
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Records a submitted query in this profile's search history.
    pub async fn remember(word: String, time: String) -> Result<(), String> {
        let word = words(&word)?;
        let session = crate::runtime().await?;
        blocking(move || {
            session
                .storage()
                .history()
                .upsert_search_history(word, None, time)
                .map(|_| ())
                .map_err(|_| "无法保存搜索历史".to_owned())
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Removes one recent search.
    pub async fn forget(word: String) -> Result<(), String> {
        let session = crate::runtime().await?;
        blocking(move || {
            session
                .storage()
                .history()
                .try_delete_search_history_by_value(word)
                .map(|_| ())
                .map_err(|_| "无法删除搜索历史".to_owned())
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Updates one pin without changing the order of the other tags.
    pub async fn pin(word: String, pinned: bool) -> Result<(), String> {
        let word = words(&word)?;
        let session = crate::runtime().await?;
        blocking(move || {
            session.edit_preferences(|prefs| {
                if !pinned {
                    prefs.pinned_tags.retain(|tag| tag != &word);
                } else if !prefs.pinned_tags.contains(&word) {
                    prefs.pinned_tags.push(word);
                }
            })
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Selects a default type for subsequent visits to Search.
    pub async fn set_default(kind: String) -> Result<(), String> {
        let session = crate::runtime().await?;
        blocking(move || session.edit_preferences(|prefs| prefs.search_default_type = kind))
            .await
            .map_err(|e| e.to_string())?
    }

    /// Opens the shared work or user search with a cancellable page cursor.
    pub async fn open(uid: String, kind: String, word: String) -> Result<u32, String> {
        let word = words(&word)?;
        let request = AccountRequest::start(&uid).await?;
        let feed = if kind == "user" {
            Results::Users(request.client.user_search(word))
        } else {
            Results::Works(request.client.work_search(work_type(&kind)?, word))
        };
        register(feed)
    }

    /// Looks up completions including the translated tag names.
    pub async fn suggest(uid: String, word: String) -> Result<Vec<SearchTag>, String> {
        let word = words(&word)?;
        let request = AccountRequest::start(&uid).await?;
        Ok(request
            .complete(request.client.search_autocomplete(word))
            .await?
            .into_iter()
            .map(|tag| SearchTag {
                name: tag.name,
                translation: tag.translated_name,
                cover: None,
            })
            .collect())
    }

    /// Gets trending tags with cached previews for illustrations or novels.
    pub async fn trending(uid: String, kind: String) -> Result<Vec<SearchTag>, String> {
        let request = AccountRequest::start(&uid).await?;
        Ok(request
            .complete(request.client.work_trending_tags_unified(work_type(&kind)?))
            .await?
            .into_iter()
            .map(|tag| SearchTag {
                name: tag.tag,
                translation: tag.translated_name,
                cover: tag
                    .illust
                    .image_urls
                    .square_medium
                    .or(tag.illust.image_urls.medium)
                    .filter(|url| preview_url(url)),
            })
            .collect())
    }

    /// Reads popular previews separately from the paged result list.
    pub async fn popular(
        uid: String,
        kind: String,
        word: String,
    ) -> Result<Vec<DiscoveryCard>, String> {
        let request = AccountRequest::start(&uid).await?;
        let word = words(&word)?;
        let target = Some("partial_match_for_tags".to_owned());
        Ok(match work_type(&kind)? {
            SimpleWorkKind::Novel => request
                .complete(
                    request
                        .client
                        .popular_preview_novel(word, target, None, None, None),
                )
                .await?
                .into_iter()
                .map(|novel| card(WorkEntry::NovelWork { novel }))
                .collect(),
            SimpleWorkKind::Illustration => request
                .complete(
                    request
                        .client
                        .popular_preview_illust(word, target, None, None, None),
                )
                .await?
                .into_iter()
                .map(|illustration| card(WorkEntry::Illust { illustration }))
                .collect(),
        })
    }
}
