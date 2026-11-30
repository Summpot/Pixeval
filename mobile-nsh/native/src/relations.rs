use crate::accounts::profile::AccountRequest;
use crate::routes::LinkTarget;
use nsh_core::prelude::*;
use pixeval_mako::{BookmarkDetail, PrivacyRestrict, SimpleWorkKind};

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct Relation {
    pub active: bool,
    pub private: bool,
    pub tags: Vec<String>,
}

fn state(bookmark: BookmarkDetail) -> Relation {
    Relation {
        active: bookmark.is_bookmarked,
        private: bookmark.restrict == PrivacyRestrict::Private,
        tags: bookmark
            .tags
            .into_iter()
            .filter(|t| t.is_registered)
            .map(|t| t.name)
            .collect(),
    }
}

fn id(value: &str) -> Result<i64, String> {
    value
        .parse::<i64>()
        .ok()
        .filter(|v| *v > 0)
        .ok_or_else(|| "无效的 Pixiv ID".into())
}

fn kind(target: &LinkTarget) -> Result<SimpleWorkKind, String> {
    match target.kind.as_str() {
        "artwork" => Ok(SimpleWorkKind::Illustration),
        "novel" => Ok(SimpleWorkKind::Novel),
        _ => Err("此条目不支持收藏".into()),
    }
}

/// Public and private Pixiv bookmarks and follows for the selected account.
#[module]
pub struct PixivRelations;

#[module]
impl PixivRelations {
    /// Re-reads the server's confirmed visibility and registered tags.
    pub async fn read(uid: String, target: LinkTarget) -> Result<Relation, String> {
        let request = AccountRequest::start(&uid).await?;
        let number = id(&target.id)?;
        if target.kind == "user" {
            let follow = request
                .complete(request.client.get_user_follow_detail(number))
                .await?
                .follow_detail;
            return Ok(Relation {
                active: follow.is_followed,
                private: follow.restrict == Some(PrivacyRestrict::Private),
                tags: vec![],
            });
        }
        Ok(state(
            request
                .complete(
                    request
                        .client
                        .get_bookmark_detail_unified(kind(&target)?, number),
                )
                .await?,
        ))
    }

    /// Sends a single user-requested change. The caller subsequently reads back the result.
    pub async fn update(uid: String, target: LinkTarget, value: Relation) -> Result<(), String> {
        let request = AccountRequest::start(&uid).await?;
        let number = id(&target.id)?;
        let privacy = if value.private {
            PrivacyRestrict::Private
        } else {
            PrivacyRestrict::Public
        };
        let changed = if target.kind == "user" {
            if number == id(&uid)? {
                return Err("无法关注自己".into());
            }
            request
                .complete(request.client.set_follow(number, value.active, privacy))
                .await?
        } else {
            request
                .complete(request.client.set_bookmark(
                    kind(&target)?,
                    number,
                    value.active,
                    privacy,
                    Some(value.tags),
                ))
                .await?
        };
        if changed.success {
            Ok(())
        } else {
            Err("Pixiv 未确认本次更改".into())
        }
    }
}

#[cfg(test)]
#[test]
fn only_registered_tags_are_included_when_editing_a_bookmark() {
    use pixeval_mako::BookmarkTag;
    let detail = BookmarkDetail {
        is_bookmarked: true,
        restrict: PrivacyRestrict::Private,
        tags: vec![
            BookmarkTag {
                name: "available".into(),
                is_registered: false,
                ..Default::default()
            },
            BookmarkTag {
                name: "on this work".into(),
                is_registered: true,
                ..Default::default()
            },
        ],
    };
    assert_eq!(
        state(detail),
        Relation {
            active: true,
            private: true,
            tags: vec!["on this work".into()]
        }
    );
}
