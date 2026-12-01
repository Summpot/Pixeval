use super::{Active, epoch, observe_epoch, runtime};
use crate::discovery::avatar_url;
use async_compat::Compat;
use nsh_core::prelude::*;
use pixeval_mako::{MakoClient, MakoError, SingleUserResponse};
use std::num::NonZeroU64;
use std::sync::Arc;

pub(crate) struct AccountRequest {
    pub(crate) client: Arc<MakoClient>,
    pub(crate) uid: i64,
    generation: u64,
    changes: tokio::sync::watch::Receiver<u64>,
}

impl AccountRequest {
    pub(crate) async fn start(uid: &str) -> Result<Self, String> {
        let generation = epoch();
        let session = runtime().await?;
        let uid: NonZeroU64 = uid.parse().map_err(|_| nsh_core::t!("account.InvalidUid"))?;
        if generation != epoch() || global::<Active>().get_untracked().uid != Some(uid) {
            return Err(nsh_core::t!("account.Changed"));
        }
        Ok(Self {
            client: session.client(),
            uid: i64::try_from(uid.get()).map_err(|_| nsh_core::t!("account.InvalidUid"))?,
            generation,
            changes: observe_epoch(),
        })
    }

    pub(crate) async fn local<T: Send + 'static>(
        &self,
        operation: impl FnOnce(&pixeval_native::app::mobile::MobileRuntime) -> Result<T, String>
        + Send
        + 'static,
    ) -> Result<T, String> {
        super::edit_profile(self.generation, operation).await
    }

    pub(crate) async fn complete<T>(
        &self,
        request: impl Future<Output = Result<T, MakoError>>,
    ) -> Result<T, String> {
        let mut changes = self.changes.clone();
        let response = tokio::select! {
            biased;
            _ = changes.changed() => return Err(nsh_core::t!("account.Changed")),
            result = Compat::new(request) => result,
        };
        if self.generation != epoch() {
            return Err(nsh_core::t!("account.Changed"));
        }
        response.map_err(|failure| match failure {
            MakoError::Unauthorized => nsh_core::t!("account.AuthExpired"),
            MakoError::ApiStatus { code: 403, .. } => nsh_core::t!("account.NoAccess"),
            // The shared feed iterator retains its fetch error as a string.
            MakoError::Network { ref message }
                if message.starts_with("API status error (403):") =>
            {
                nsh_core::t!("account.NoAccess")
            }
            MakoError::Network { ref message } if message == "Unauthorized" => {
                nsh_core::t!("account.AuthExpired")
            }
            MakoError::Auth { .. } => nsh_core::t!("account.AuthFailure"),
            MakoError::RateLimited { retry_after_secs } => {
                nsh_core::t!("account.RateLimited", seconds = retry_after_secs)
            }
            MakoError::ApiStatus { code, .. } => nsh_core::t!("account.StatusError", code = code),
            MakoError::Network { .. } => nsh_core::t!("account.Offline"),
            _ => nsh_core::t!("account.ResponseError"),
        })
    }
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct ProfileStat {
    pub label: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct OwnProfile {
    pub name: String,
    pub avatar: Option<String>,
    pub handle: String,
    pub about: Option<String>,
    pub region: Option<String>,
    pub stats: Vec<ProfileStat>,
}

pub(crate) fn profile(uid: i64, info: SingleUserResponse) -> Result<OwnProfile, String> {
    if info.user.id != uid {
        return Err("返回的用户与当前账号不一致".into());
    }
    let data = info.profile;
    let stats = [
        ("search.Illustration", data.total_illusts),
        ("search.Manga", data.total_manga),
        ("search.Novel", data.total_novels),
        ("links.Following", data.total_follow_users),
        ("links.PublicBookmarks", data.total_illust_bookmarks_public),
    ]
    .into_iter()
    .filter_map(|(label, count)| {
        count.filter(|v| *v >= 0).map(|v| ProfileStat {
            label: label.into(),
            value: v.to_string(),
        })
    })
    .collect();
    Ok(OwnProfile {
        name: info.user.name,
        avatar: avatar_url(&info.user.profile_image_urls),
        handle: info.user.account,
        about: info.user.comment,
        region: data.region,
        stats,
    })
}

/// Reads and changes account-level options for the signed-in Pixiv user.
#[module]
pub struct PixivAccount;

#[module]
impl PixivAccount {
    /// Reads the signed-in user's public profile.
    pub async fn own_profile(uid: String) -> Result<OwnProfile, String> {
        let request = AccountRequest::start(&uid).await?;
        let mut info = profile(
            request.uid,
            request
                .complete(request.client.get_user_detail(request.uid))
                .await?,
        )?;
        for stat in &mut info.stats {
            stat.label = nsh_core::t!(&stat.label);
        }
        Ok(info)
    }

    /// Reads the Pixiv account's current AI display preference.
    pub async fn show_ai(uid: String) -> Result<bool, String> {
        let request = AccountRequest::start(&uid).await?;
        Ok(request
            .complete(request.client.get_ai_show_settings())
            .await?
            .show_ai)
    }

    /// Updates Pixiv and returns the value acknowledged by the server.
    pub async fn set_show_ai(uid: String, enabled: bool) -> Result<bool, String> {
        let request = AccountRequest::start(&uid).await?;
        Ok(request
            .complete(request.client.post_ai_show_settings(enabled))
            .await?
            .show_ai)
    }
}

#[cfg(test)]
#[test]
fn profile_checks_identity_and_distinguishes_missing_counts_from_zero() {
    let fixture: SingleUserResponse = serde_json::from_value(serde_json::json!({
        "user": { "id": 42, "name": "Fixture", "account": "fixture",
            "profile_image_urls": { "medium": "https://i.pximg.net/user-profile/42.jpg" } },
        "profile": { "total_illusts": 0, "total_novels": 7 }
    }))
    .unwrap();
    assert!(profile(31, fixture.clone()).is_err());
    let mut legacy = fixture.clone();
    legacy.user.profile_image_urls = Default::default();
    assert_eq!(profile(42, legacy).unwrap().avatar, None);
    let out = profile(42, fixture).unwrap();
    assert_eq!(
        out.avatar.as_deref(),
        Some("https://i.pximg.net/user-profile/42.jpg")
    );
    assert_eq!(
        out.stats
            .iter()
            .map(|s| (s.label.as_str(), s.value.as_str()))
            .collect::<Vec<_>>(),
        [("search.Illustration", "0"), ("search.Novel", "7")]
    );
}
