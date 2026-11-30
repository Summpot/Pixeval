use crate::accounts::profile::AccountRequest;
use crate::discovery::{DiscoveryCard, Results, preview_url, register};
use crate::search_filters::{SearchFilters, WorkSearch, build};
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
        return Err("search.EnterTerm".into());
    }
    Ok(word.to_owned())
}

fn work_type(kind: &str) -> Result<SimpleWorkKind, String> {
    match kind {
        "illust" => Ok(SimpleWorkKind::Illustration),
        "novel" => Ok(SimpleWorkKind::Novel),
        _ => Err("search.ChooseWork".into()),
    }
}

/// Search history and Pixiv lookup for the current profile.
#[module]
pub struct PixivSearch;

async fn checked_query(
    request: Option<&AccountRequest>,
    kind: &str,
    word: String,
    filters: &SearchFilters,
) -> Result<WorkSearch, String> {
    let restricted =
        filters.sort == "popular_desc" || (kind == "novel" && !filters.length.is_empty());
    let premium = if restricted && let Some(auth) = request {
        match auth.client.get_user() {
            Some(user) => user.is_premium,
            None => {
                auth.complete(auth.client.refresh_token())
                    .await?
                    .user
                    .ok_or("search.MembershipError")?
                    .is_premium
            }
        }
    } else {
        false
    };
    build(
        kind,
        word,
        filters,
        premium,
        &pixeval_mako::catalog::search_max_date(),
    )
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct SearchChoice {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct SearchChoices {
    pub tools: Vec<String>,
    pub languages: Vec<SearchChoice>,
    pub genres: Vec<SearchChoice>,
}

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
                .map_err(|_| "search.HistoryRead".to_string())?;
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
                .map_err(|_| "search.HistoryWrite".to_owned())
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
                .map_err(|_| "search.HistoryDelete".to_owned())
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
    pub async fn open(
        uid: String,
        kind: String,
        word: String,
        filters: SearchFilters,
    ) -> Result<u32, String> {
        let word = words(&word)?;
        let request = AccountRequest::start(&uid).await?;
        let feed = if kind == "user" {
            Results::Users(request.client.user_search(word))
        } else {
            Results::Works(
                match checked_query(Some(&request), &kind, word, &filters).await? {
                    WorkSearch::Art(params) => request.client.search_illustration_works(&params),
                    WorkSearch::Novel(params) => request.client.search_novel_works(&params),
                },
            )
        };
        register(feed)
    }

    /// Checks the query before navigation and explains membership and mutually exclusive constraints.
    pub async fn validate(
        uid: Option<String>,
        kind: String,
        filters: SearchFilters,
    ) -> Result<(), String> {
        if kind == "user" {
            return Ok(());
        }
        let auth = match uid {
            Some(uid) => Some(AccountRequest::start(&uid).await?),
            None => None,
        };
        checked_query(auth.as_ref(), &kind, String::new(), &filters)
            .await
            .map(|_| ())
    }

    /// Reads the current tool, language and original-novel genre options from Pixiv.
    pub async fn choices(uid: String) -> Result<SearchChoices, String> {
        let request = AccountRequest::start(&uid).await?;
        let options = request
            .complete(request.client.get_search_options())
            .await?;
        Ok(SearchChoices {
            tools: options.illust.tools,
            languages: options
                .novel
                .languages
                .into_iter()
                .map(|v| SearchChoice {
                    id: v.code,
                    label: v.name,
                })
                .collect(),
            genres: options
                .novel
                .genres
                .into_iter()
                .map(|v| SearchChoice {
                    id: v.id.to_string(),
                    label: v.label,
                })
                .collect(),
        })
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
        filters: SearchFilters,
    ) -> Result<Vec<DiscoveryCard>, String> {
        let request = AccountRequest::start(&uid).await?;
        let word = words(&word)?;
        let query = checked_query(Some(&request), &kind, word, &filters).await?;
        let entries = match query {
            WorkSearch::Novel(p) => request
                .complete(request.client.popular_preview_novel(
                    p.word,
                    Some(p.search_target.as_str().into()),
                    p.search_ai_type,
                    p.start_date.and_then(|v| v.format().ok()),
                    p.end_date.and_then(|v| v.format().ok()),
                ))
                .await?
                .into_iter()
                .map(|novel| WorkEntry::NovelWork { novel })
                .collect(),
            WorkSearch::Art(p) => request
                .complete(request.client.popular_preview_illust(
                    p.word,
                    Some(p.search_target.as_str().into()),
                    p.search_ai_type,
                    p.start_date.and_then(|v| v.format().ok()),
                    p.end_date.and_then(|v| v.format().ok()),
                ))
                .await?
                .into_iter()
                .map(|illustration| WorkEntry::Illust { illustration })
                .collect(),
        };
        request.local(move |session| crate::discovery::filtered_previews(session, entries)).await
    }
}
