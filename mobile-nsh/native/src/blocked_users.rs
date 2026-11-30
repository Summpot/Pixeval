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
        .ok_or_else(|| "请输入有效的正整数 UID".into())
}

/// Manages the local author block list belonging to the selected profile.
#[module]
pub struct BlockedUsers;
#[module]
impl BlockedUsers {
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
            profile.parse().map_err(|_| "资料无效")?,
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
        let revision = profile.parse().map_err(|_| "资料无效")?;
        if revision != epoch() {
            return Err("资料已切换".into());
        }
        let uid = id(&target)?;
        let row = id(&row)?;
        let auth = AccountRequest::start(&owner).await?;
        let user = auth.complete(auth.client.get_user_detail(uid)).await?.user;
        if user.id != uid {
            return Err("返回的作者 UID 不匹配".into());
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
                Err("此屏蔽记录已经更改".into())
            }
        })
        .await
    }
}

#[test]
fn a_late_profile_refresh_cannot_recreate_or_replace_a_newer_block() {
    let dir = tempfile::tempdir().unwrap();
    let rt = crate::open_runtime(dir.path()).unwrap();
    let db = rt.storage();
    db.block_user_id(42).unwrap();
    let row = db.get_all_blocked_users().unwrap()[0].history_entry_id;
    assert!(
        db.refresh_blocked_user(row, 42, "作者", "", "artist")
            .unwrap()
    );
    db.block_user_id(42).unwrap();
    assert_eq!(db.get_all_blocked_users().unwrap()[0].user_name, "作者");
    db.try_delete_blocked_user(42).unwrap();
    assert!(!db.refresh_blocked_user(row, 42, "旧名", "", "old").unwrap());
    db.block_user_id(42).unwrap();
    assert!(!db.refresh_blocked_user(row, 42, "旧名", "", "old").unwrap());
    assert!(db.get_all_blocked_users().unwrap()[0].user_name.is_empty());
}
