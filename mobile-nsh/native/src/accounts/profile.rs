use super::{Active, epoch, observe_epoch, runtime};
use async_compat::Compat;
use nsh_core::prelude::*;
use pixeval_mako::{MakoClient, MakoError, SingleUserResponse};
use std::num::NonZeroU64;
use std::sync::Arc;

pub(crate) struct AccountRequest {
    pub(crate) client: Arc<MakoClient>,
    session: std::sync::Weak<pixeval_native::app::mobile::MobileRuntime>,
    pub(crate) uid: i64,
    generation: u64,
    changes: tokio::sync::watch::Receiver<u64>,
}

impl AccountRequest {
    pub(crate) async fn start(uid: &str) -> Result<Self, String> {
        let generation = epoch();
        let session = runtime().await?;
        let uid: NonZeroU64 = uid.parse().map_err(|_| "账号 UID 无效")?;
        if generation != epoch() || global::<Active>().get_untracked().uid != Some(uid) {
            return Err("账号已切换，请重新打开此页".into());
        }
        Ok(Self {
            client: session.client(),
            session: Arc::downgrade(&session),
            uid: i64::try_from(uid.get()).map_err(|_| "账号 UID 无效")?,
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
        let gate = global::<super::Gate>().get_untracked().0;
        let _guard = gate.lock().await;
        if self.generation != epoch() {
            return Err("账号已切换，请重新打开此页".into());
        }
        let session = self.session.upgrade().ok_or("资料已关闭")?;
        blocking(move || operation(&session))
            .await
            .map_err(|e| e.to_string())?
    }

    pub(crate) async fn complete<T>(
        &self,
        request: impl Future<Output = Result<T, MakoError>>,
    ) -> Result<T, String> {
        let mut changes = self.changes.clone();
        let response = tokio::select! {
            biased;
            _ = changes.changed() => return Err("账号已切换，请重新打开此页".into()),
            result = Compat::new(request) => result,
        };
        if self.generation != epoch() {
            return Err("账号已切换，请重新打开此页".into());
        }
        response.map_err(|failure| match failure {
            MakoError::Unauthorized => "登录已失效，请重新登录".into(),
            MakoError::ApiStatus { code: 403, .. } => "当前账号无权查看此内容".into(),
            // The shared feed iterator retains its fetch error as a string.
            MakoError::Network { ref message }
                if message.starts_with("API status error (403):") =>
            {
                "当前账号无权查看此内容".into()
            }
            MakoError::Network { ref message } if message == "Unauthorized" => {
                "登录已失效，请重新登录".into()
            }
            MakoError::Auth { .. } => "认证请求失败，请重试或重新登录".into(),
            MakoError::RateLimited { retry_after_secs } => {
                format!("请求过于频繁，请在 {retry_after_secs} 秒后重试")
            }
            MakoError::ApiStatus { code, .. } => format!("Pixiv 返回 {code}，请稍后重试"),
            MakoError::Network { .. } => "无法连接 Pixiv，请检查网络后重试".into(),
            _ => "无法读取 Pixiv 响应".into(),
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
        ("插画", data.total_illusts),
        ("漫画", data.total_manga),
        ("小说", data.total_novels),
        ("关注", data.total_follow_users),
        ("公开收藏", data.total_illust_bookmarks_public),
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
        profile(
            request.uid,
            request
                .complete(request.client.get_user_detail(request.uid))
                .await?,
        )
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
    let mut fixture = SingleUserResponse::default();
    fixture.user.id = 42;
    fixture.profile.total_illusts = Some(0);
    fixture.profile.total_novels = Some(7);
    assert!(profile(31, fixture.clone()).is_err());
    let out = profile(42, fixture).unwrap();
    assert_eq!(
        out.stats
            .iter()
            .map(|s| (s.label.as_str(), s.value.as_str()))
            .collect::<Vec<_>>(),
        [("插画", "0"), ("小说", "7")]
    );
}
