use crate::accounts::profile::AccountRequest;
use crate::discovery::{avatar_url, preview_url};
use crate::routes::LinkTarget;
use nsh_core::prelude::*;
use pixeval_mako::{CommentRecord, MakoError};

#[cfg(test)]
mod submission_tests;

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct Thread {
    pub work: LinkTarget,
    pub parent: Option<String>,
}

fn id(value: &str) -> Result<i64, String> {
    value
        .parse::<i64>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| "comments.InvalidId".into())
}

impl Thread {
    pub(crate) fn identity(&self) -> Result<(bool, i64, Option<i64>), String> {
        let novel = match self.work.kind.as_str() {
            "novel" => true,
            "artwork" => false,
            _ => return Err("comments.NoThread".into()),
        };
        Ok((
            novel,
            id(&self.work.id)?,
            self.parent.as_deref().map(id).transpose()?,
        ))
    }
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct Comment {
    pub id: String,
    pub user_id: String,
    pub name: String,
    pub avatar: Option<String>,
    pub date: String,
    pub text: String,
    pub stamp: Option<String>,
    pub replies: bool,
    pub own: bool,
}

pub(super) fn comment(value: CommentRecord, uid: i64) -> Comment {
    Comment {
        id: value.id.to_string(),
        user_id: value.user.id.to_string(),
        name: value.user.name,
        avatar: avatar_url(&value.user.profile_image_urls),
        date: value.date,
        text: value.comment,
        replies: value.has_replies,
        own: value.user.id == uid,
        stamp: value.stamp.and_then(|s| {
            if preview_url(&s.stamp_url) {
                Some(s.stamp_url)
            } else if s.stamp_id > 0 {
                Some(format!(
                    "https://s.pximg.net/common/images/stamp/generated-stamps/{}_s.jpg",
                    s.stamp_id
                ))
            } else {
                None
            }
        }),
    }
}

fn next_offset(url: Option<String>, previous: i64) -> Result<Option<String>, String> {
    let Some(url) = url else { return Ok(None) };
    let next = url
        .split_once('?')
        .and_then(|(_, query)| {
            query.split('&').find_map(|pair| {
                let (key, value) = pair.split_once('=')?;
                (key == "offset")
                    .then(|| value.parse::<i64>().ok())
                    .flatten()
            })
        })
        .filter(|n| *n > previous)
        .ok_or("comments.NextPage")?;
    Ok(Some(next.to_string()))
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct Page {
    pub items: Vec<Comment>,
    pub next: Option<String>,
}

enum Submission {
    Accepted(Option<CommentRecord>),
    Rejected(String),
}

impl Submission {
    fn from_response(
        response: Result<Option<CommentRecord>, MakoError>,
    ) -> Result<Self, MakoError> {
        match response {
            Ok(row) => Ok(Self::Accepted(row)),
            Err(MakoError::Unauthorized) => Ok(Self::Rejected("account.AuthExpired".into())),
            Err(MakoError::ApiStatus { code: 403, .. }) => {
                Ok(Self::Rejected("comments.Forbidden".into()))
            }
            Err(MakoError::ApiStatus {
                code: 400 | 404 | 422,
                ..
            }) => Ok(Self::Rejected(
                "comments.Rejected".into(),
            )),
            Err(MakoError::RateLimited { retry_after_secs }) => Ok(Self::Rejected(format!(
                "account.RateLimited:{retry_after_secs}"
            ))),
            Err(other) => Err(other),
        }
    }

    fn finish(
        self,
        dir: &std::path::Path,
        thread: &Thread,
        sent_text: Option<&str>,
        guard: std::fs::File,
    ) -> Result<Option<CommentRecord>, String> {
        use crate::comment_drafts;
        if matches!(self, Self::Accepted(_))
            && let Some(sent) = sent_text
            && comment_drafts::read(dir, thread)? == sent
        {
            comment_drafts::write(dir, thread, "")?;
        }
        drop(guard);
        comment_drafts::finish(dir, thread)?;
        match self {
            Self::Accepted(row) => Ok(row),
            Self::Rejected(reason) => Err(reason),
        }
    }
}

/// Reads comments and replies under the active Pixiv account.
#[module]
pub struct PixivComments;

#[module]
impl PixivComments {
    /// Checks for a send interrupted by a lost response or process restart.
    pub async fn pending(uid: String, thread: Thread) -> Result<bool, String> {
        AccountRequest::start(&uid)
            .await?
            .local(move |s| {
                crate::comment_drafts::pending(std::path::Path::new(&s.directories().data), &thread)
            })
            .await
    }
    /// A user has checked the thread after a previous response was lost.
    pub async fn acknowledge(uid: String, thread: Thread) -> Result<(), String> {
        AccountRequest::start(&uid)
            .await?
            .local(move |s| {
                crate::comment_drafts::finish(std::path::Path::new(&s.directories().data), &thread)
            })
            .await
    }
    /// Reads the draft identified by account, work type, work ID and reply ID.
    pub async fn draft(uid: String, thread: Thread) -> Result<String, String> {
        AccountRequest::start(&uid)
            .await?
            .local(move |session| {
                crate::comment_drafts::read(
                    std::path::Path::new(&session.directories().data),
                    &thread,
                )
            })
            .await
    }

    /// Atomically replaces the thread's text and clears an empty draft.
    pub async fn save_draft(uid: String, thread: Thread, text: String) -> Result<(), String> {
        AccountRequest::start(&uid)
            .await?
            .local(move |session| {
                crate::comment_drafts::write(
                    std::path::Path::new(&session.directories().data),
                    &thread,
                    &text,
                )
            })
            .await
    }

    /// Returns only a comment acknowledged by Pixiv. Some successful responses omit its ID.
    pub async fn send(
        uid: String,
        thread: Thread,
        text: String,
        stamp: Option<i32>,
    ) -> Result<Option<Comment>, String> {
        let request = AccountRequest::start(&uid).await?;
        let (novel, work, parent) = thread.identity()?;
        if stamp.is_some_and(|n| n <= 0)
            || (stamp.is_some() && !text.is_empty())
            || (stamp.is_none() && (text.trim().is_empty() || text.chars().count() > 140))
        {
            return Err("comments.ContentError".into());
        }
        let pending_thread = thread.clone();
        let guard = request
            .local(move |s| {
                crate::comment_drafts::begin(
                    std::path::Path::new(&s.directories().data),
                    &pending_thread,
                )
            })
            .await?;
        let posting = request.client.add_work_comment(
            novel,
            work,
            text.clone(),
            parent,
            stamp.map(i64::from),
        );
        let outcome = request
            .complete(async { Submission::from_response(posting.await) })
            .await?;
        let row = request
            .local(move |s| {
                let dir = s.directories().data;
                outcome.finish(
                    std::path::Path::new(&dir),
                    &thread,
                    stamp.is_none().then_some(text.as_str()),
                    guard,
                )
            })
            .await?;
        Ok(row
            .filter(|r| r.id > 0 && r.user.id == request.uid)
            .map(|r| comment(r, request.uid)))
    }

    /// Deletes a selected comment; Pixiv enforces ownership.
    pub async fn remove(uid: String, thread: Thread, comment_id: String) -> Result<(), String> {
        let request = AccountRequest::start(&uid).await?;
        let (novel, _, _) = thread.identity()?;
        if request
            .complete(request.client.delete_work_comment(novel, id(&comment_id)?))
            .await?
            .success
        {
            Ok(())
        } else {
            Err("comments.DeleteUnconfirmed".into())
        }
    }
    /// A retry uses the same offset and never forwards a server-provided URL.
    pub async fn page(uid: String, thread: Thread, after: Option<String>) -> Result<Page, String> {
        let request = AccountRequest::start(&uid).await?;
        let (novel, work, parent) = thread.identity()?;
        let offset = after.as_deref().map(id).transpose()?;
        let result = if let Some(parent) = parent {
            request
                .complete(
                    request
                        .client
                        .get_work_comment_replies(novel, parent, offset),
                )
                .await?
        } else {
            request
                .complete(request.client.get_work_comments(novel, work, offset))
                .await?
        };
        Ok(Page {
            items: result
                .comments
                .into_iter()
                .map(|row| comment(row, request.uid))
                .collect(),
            next: next_offset(result.next_url, offset.unwrap_or(0))?,
        })
    }
}

#[test]
fn comment_offsets_advance_and_stickers_keep_full_width_ids() {
    assert_eq!(
        next_offset(
            Some("https://example.test/?filter=android&offset=31".into()),
            1
        )
        .unwrap()
        .as_deref(),
        Some("31")
    );
    assert!(next_offset(Some("https://example.test/?offset=31".into()), 31).is_err());
    assert_eq!(next_offset(None, 31).unwrap(), None);
    let original = CommentRecord {
        id: 9_007_199_254_740_993,
        user: pixeval_mako::User {
            id: 77,
            ..Default::default()
        },
        stamp: Some(pixeval_mako::StampInfo {
            stamp_id: 301,
            stamp_url: String::new(),
        }),
        ..Default::default()
    };
    let row = comment(original, 77);
    assert_eq!(row.id, "9007199254740993");
    assert_eq!(row.avatar, None);
    assert!(row.own && row.stamp.unwrap().ends_with("/301_s.jpg"));
}

#[cfg(test)]
#[test]
fn comment_avatars_use_the_authors_profile_and_keep_the_author_id_as_text() {
    let fixture: CommentRecord = serde_json::from_value(serde_json::json!({
        "id": 1, "comment": "fixture", "date": "2025-01-01T00:00:00Z",
        "user": { "id": 9007199254740993_i64, "name": "Artist", "account": "artist",
            "profile_image_urls": { "px_50x50": "https://i.pximg.net/user-profile/artist.jpg" } }
    }))
    .unwrap();
    let row = comment(fixture, 77);
    assert_eq!(row.user_id, "9007199254740993");
    assert_eq!(
        row.avatar.as_deref(),
        Some("https://i.pximg.net/user-profile/artist.jpg")
    );
    assert!(!row.own);
}
