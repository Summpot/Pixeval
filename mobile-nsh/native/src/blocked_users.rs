use crate::accounts::{edit_profile, epoch, profile::AccountRequest};
use nsh_core::prelude::*;

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct BlockedArtist {
    pub row: String,
    pub id: String,
    pub name: String,
    pub account: String,
}
#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct BlockedList {
    pub profile: String,
    pub items: Vec<BlockedArtist>,
}
fn id(value: &str) -> Result<i64, String> {
    value
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or_else(|| "works.InvalidAuthor".into())
}

pub(crate) fn block_from_detail(
    session: &pixeval_native::app::mobile::MobileRuntime,
    author: bool,
    value: &str,
) -> Result<(), String> {
    if author {
        return session
            .storage()
            .block_user_id(id(value)?)
            .map_err(|e| e.to_string());
    }
    let tag = value.trim();
    if tag.is_empty() {
        return Err("works.EmptyTag".into());
    }
    session.edit_preferences(|prefs| {
        if !prefs.blocked_tags.iter().any(|existing| existing == tag) {
            prefs.blocked_tags.push(tag.to_owned());
        }
    })
}

/// Manages the local author block list belonging to the selected profile.
#[module]
pub struct BlockedUsers;
#[module]
impl BlockedUsers {
    /// Adds a local block only to the profile that supplied the displayed detail.
    pub async fn from_detail(owner: String, author: bool, value: String) -> Result<(), String> {
        let request = AccountRequest::start(&owner).await?;
        request
            .local(move |session| block_from_detail(session, author, &value))
            .await
    }
    /// Lists the active profile's stored author records, including their stable row IDs.
    pub async fn list() -> Result<BlockedList, String> {
        let revision = epoch();
        crate::runtime().await?;
        edit_profile(revision, move |session| {
            let users = session
                .storage()
                .get_all_blocked_users()
                .map_err(|e| e.to_string())?;
            Ok(BlockedList {
                profile: revision.to_string(),
                items: users
                    .into_iter()
                    .map(|user| BlockedArtist {
                        row: user.history_entry_id.to_string(),
                        id: user.id.to_string(),
                        name: user.user_name,
                        account: user.account,
                    })
                    .collect(),
            })
        })
        .await
    }

    /// Adds or removes one positive Pixiv UID without a network request.
    pub async fn change(profile: String, target: String, block: bool) -> Result<(), String> {
        let uid = id(&target)?;
        edit_profile(
            profile.parse().map_err(|_| "works.InvalidProfile")?,
            move |session| {
                let db = session.storage();
                if block {
                    db.block_user_id(uid)
                } else {
                    db.try_delete_blocked_user(uid).map(|_| ())
                }
                .map_err(|e| e.to_string())
            },
        )
        .await
    }

    /// Refreshes an existing block from Pixiv if both its profile and record still match.
    pub async fn refresh(
        profile: String,
        owner: String,
        target: String,
        row: String,
    ) -> Result<(), String> {
        let revision = profile.parse().map_err(|_| "works.InvalidProfile")?;
        if revision != epoch() {
            return Err("works.ProfileChanged".into());
        }
        let uid = id(&target)?;
        let row = id(&row)?;
        let auth = AccountRequest::start(&owner).await?;
        let user = auth.complete(auth.client.get_user_detail(uid)).await?.user;
        if user.id != uid {
            return Err("works.WrongAuthor".into());
        }
        edit_profile(revision, move |session| {
            let updated = session
                .storage()
                .refresh_blocked_user(
                    row,
                    uid,
                    &user.name,
                    user.profile_image_urls.medium.as_deref().unwrap_or(""),
                    &user.account,
                )
                .map_err(|e| e.to_string())?;
            if updated {
                Ok(())
            } else {
                Err("works.BlockChanged".into())
            }
        })
        .await
    }
}
