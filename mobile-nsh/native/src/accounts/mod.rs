mod binding;
mod browser;
mod catalog;
#[cfg(target_os = "android")]
pub(super) mod scheduled;
pub(super) mod profile;
#[cfg(test)]
mod tests;
mod transition;
mod vault;

use transition::{Action, Transition};

use binding::Binding;
use catalog::{Account, Accounts, directories};
use nsh_core::prelude::*;
use pixeval_native::app::mobile::MobileRuntime;
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use vault::{PlatformVault, TokenVault};

#[derive(Clone, Default)]
struct Gate(Arc<tokio::sync::Mutex<()>>);

#[derive(Clone, Default)]
struct LoginAttempt(Arc<AtomicU64>);

#[derive(Clone)]
struct Epoch(tokio::sync::watch::Sender<u64>);

impl Default for Epoch {
    fn default() -> Self {
        Self(tokio::sync::watch::channel(0).0)
    }
}

pub(super) fn observe_epoch() -> tokio::sync::watch::Receiver<u64> {
    global::<Epoch>().get_untracked().0.subscribe()
}

pub(super) fn epoch() -> u64 {
    *global::<Epoch>().get_untracked().0.borrow()
}

pub(super) fn is_guest() -> bool {
    global::<Active>().get_untracked().uid.is_none()
}

#[derive(Clone, Default)]
struct Active {
    uid: Option<NonZeroU64>,
    binding: Option<Arc<Binding>>,
}

type Loaded = (Arc<MobileRuntime>, Active);

fn root() -> Result<PathBuf, String> {
    data_dir().ok_or_else(|| "宿主未提供应用私有目录".into())
}

fn load(
    root: &Path,
    uid: Option<NonZeroU64>,
    token: Option<String>,
    vault: Arc<dyn TokenVault>,
    restore_downloads: bool,
) -> Result<Loaded, String> {
    let dirs = directories(root, uid);
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pixeval_native::app::mobile::register_system_proxy(crate::proxy_settings::resolve);
    let loaded = match uid {
        None => (MobileRuntime::prepare_profile(dirs, None)?, Active::default()),
        Some(uid) => {
            let token = token.ok_or("此账号需要重新登录")?;
            let cookie = vault.get(Some(uid), vault::Secret::Cookie)?;
            let binding = Arc::new(Binding::new(uid, vault, token.clone()));
            let session = MobileRuntime::prepare_profile(dirs, Some(binding.clone()))?;
            session.client().set_profile_cookie(cookie);
            session.client().set_refresh_token(token);
            (
                session,
                Active {
                    uid: Some(uid),
                    binding: Some(binding),
                },
            )
        }
    };
    #[cfg(target_os = "android")]
    crate::android_mp4::configure(&loaded.0);
    #[cfg(target_os = "ios")]
    crate::ios_mp4::configure(&loaded.0);
    if restore_downloads {
        loaded.0.restore_downloads();
    }
    Ok(loaded)
}

fn restore(root: &Path, vault: Arc<dyn TokenVault>) -> Result<Loaded, String> {
    restore_profile(root, vault, true)
}

fn restore_profile(root: &Path, vault: Arc<dyn TokenVault>, downloads: bool) -> Result<Loaded, String> {
    let mut accounts = Accounts::read(root)?;
    if let Some(uid) = accounts.active {
        if let Some(token) = vault.read(uid)? {
            return load(root, Some(uid), Some(token), vault, downloads);
        }
        accounts.active = None;
        accounts.write(root)?;
    }
    load(root, None, None, vault, downloads)
}

fn install((session, account): Loaded) -> Arc<MobileRuntime> {
    #[cfg(target_os = "android")]
    scheduled::install(&session, &account);
    #[cfg(target_os = "android")]
    crate::download_service::android::install(&session);
    global::<Active>().set(account);
    global::<crate::Session>().set(Some(session.clone()));
    session
}

pub(super) async fn runtime() -> Result<Arc<MobileRuntime>, String> {
    if let Some(session) = global::<crate::Session>().get_untracked() {
        return Ok(session);
    }
    let gate = global::<Gate>().get_untracked().0;
    let _guard = gate.lock().await;
    if let Some(session) = global::<crate::Session>().get_untracked() {
        return Ok(session);
    }
    let root = root()?;
    let loaded = blocking(move || {
        #[cfg(target_os = "android")]
        { scheduled::restore_ui(&root) }
        #[cfg(not(target_os = "android"))]
        { restore(&root, Arc::new(PlatformVault)) }
    })
        .await
        .map_err(|e| e.to_string())??;
    Ok(install(loaded))
}

pub(super) async fn edit_profile<T: Send + 'static>(
    revision: u64,
    edit: impl FnOnce(&MobileRuntime) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let gate = global::<Gate>().get_untracked().0;
    let _guard = gate.lock().await;
    if revision != epoch() {
        return Err("资料已切换，请重新打开此页".into());
    }
    let session = global::<crate::Session>()
        .get_untracked()
        .ok_or("资料已关闭")?;
    blocking(move || edit(&session))
        .await
        .map_err(|e| e.to_string())?
}

pub(super) async fn set_cookie(revision: u64, value: Option<String>) -> Result<(), String> {
    let binding = global::<Active>().get_untracked().binding.ok_or("请先登录 Pixiv 账号")?;
    edit_profile(revision, move |runtime| {
        binding.set_cookie(value.as_deref())?;
        runtime.client().set_profile_cookie(value);
        Ok(())
    }).await
}

pub(super) fn scoped_key(key: String) -> String {
    match global::<Active>().get_untracked().uid {
        Some(uid) => format!("account:{uid}:{key}"),
        None => key,
    }
}

pub(super) async fn sauce_key(owner: u64) -> Result<Option<String>, String> {
    let uid = global::<Active>().get_untracked().uid;
    edit_profile(owner, move |_| PlatformVault.get(uid, vault::Secret::SauceNao)).await
}

pub(super) async fn set_sauce_key(owner: u64, value: Option<String>) -> Result<(), String> {
    let uid = global::<Active>().get_untracked().uid;
    edit_profile(owner, move |_| match value {
        Some(key) => PlatformVault.set(uid, vault::Secret::SauceNao, &key),
        None => PlatformVault.delete(uid, vault::Secret::SauceNao),
    }).await
}

pub(super) fn share_root() -> Result<PathBuf, String> {
    let shared = root()?.join("cache").join("shared-pages");
    Ok(match global::<Active>().get_untracked().uid {
        Some(uid) => shared.join("accounts").join(uid.to_string()),
        None => shared,
    })
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct SavedAccount {
    pub uid: String,
    pub name: String,
    pub avatar: Option<String>,
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct AccountList {
    pub active_uid: Option<String>,
    pub accounts: Vec<SavedAccount>,
}

impl TryFrom<pixeval_mako::TokenUser> for Account {
    type Error = String;

    fn try_from(user: pixeval_mako::TokenUser) -> Result<Self, String> {
        Ok(Self {
            uid: user.id.parse().map_err(|_| "账号 UID 无效")?,
            name: user.name,
            avatar: crate::discovery::avatar_url(&user.profile_image_urls),
        })
    }
}

impl From<Accounts> for AccountList {
    fn from(value: Accounts) -> Self {
        Self {
            active_uid: value.active.map(|uid| uid.to_string()),
            accounts: value
                .saved
                .into_iter()
                .map(|item| SavedAccount {
                    uid: item.uid.to_string(),
                    name: item.name,
                    avatar: item.avatar.filter(|url| crate::discovery::preview_url(url)),
                })
                .collect(),
        }
    }
}

async fn change(action: Action) -> Result<AccountList, String> {
    let gate = global::<Gate>().get_untracked().0;
    let _guard = gate.lock().await;
    let attempts = global::<LoginAttempt>().get_untracked().0;
    let login_generation = match &action {
        Action::Login(_, _, generation) => Some(*generation),
        _ => None,
    };
    if let Action::Login(_, _, generation) = &action {
        if attempts.load(Ordering::SeqCst) != *generation {
            return Err("登录已取消".into());
        }
    } else {
        browser::cancel();
        attempts.fetch_add(1, Ordering::SeqCst);
    }
    let root = root()?;
    let base = root.clone();
    let next = blocking(move || Transition::prepare(&base, action, &PlatformVault))
        .await
        .map_err(|e| e.to_string())??;

    let session = global::<crate::Session>();
    let old = session.get_untracked();
    let old_account = global::<Active>().get_untracked();
    #[cfg(target_os = "android")]
    let _switching = scheduled::switching();
    if let Some(generation) = login_generation {
        // Dismissal can cancel until the committed switch starts retiring the old profile.
        attempts
            .compare_exchange(
                generation,
                generation.wrapping_add(1),
                Ordering::SeqCst,
                Ordering::SeqCst,
            )
            .map_err(|_| "登录已取消")?;
    }
    global::<Epoch>()
        .get_untracked()
        .0
        .send_modify(|generation| *generation = generation.wrapping_add(1));
    crate::shelf::cancel_selection();
    crate::artwork::cancel_scan();
    crate::original_pixels::clear();
    session.set(None);
    let previous_uid = old_account.uid;
    let mut resume_after_failure = Vec::new();
    if let Some(old) = old {
        let waiting = blocking(move || {
            let until = Instant::now() + Duration::from_secs(5);
            while Arc::strong_count(&old) > 1 && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(25));
            }
            old
        })
        .await
        .map_err(|e| e.to_string())?;
        if Arc::strong_count(&waiting) > 1 {
            session.set(Some(waiting));
            return Err("正在结束旧账号的读取，请稍后重试".into());
        }
        if let Some(binding) = old_account.binding {
            binding.retire()?;
        }
        resume_after_failure = blocking(move || {
            use pixeval_download::DownloadState;
            let snapshot = waiting.downloads().current_page_snapshot();
            let running = snapshot
                .ordinary_items
                .into_iter()
                .chain(snapshot.folders.into_iter().flat_map(|folder| folder.items))
                .filter(|item| matches!(item.state, DownloadState::Running | DownloadState::Queued))
                .map(|item| item.key)
                .collect::<Vec<_>>();
            // Drop checkpoints the queue, stops subscriptions and detaches the client's callbacks.
            drop(waiting);
            running
        })
        .await
        .map_err(|e| e.to_string())?;
    }
    global::<Active>().set(Active::default());
    crate::novel::reset_account();
    crate::discovery::reset_account();
    let base = root.clone();
    let switched = blocking(move || next.activate(&base, Arc::new(PlatformVault)))
        .await
        .map_err(|e| e.to_string())?;
    match switched {
        Ok((loaded, list)) => {
            install(loaded);
            Ok(list)
        }
        Err(failure) => {
            let recovered = blocking(move || {
                let result = restore(&root, Arc::new(PlatformVault))?;
                if previous_uid == result.1.uid {
                    let manager = result.0.downloads();
                    for key in resume_after_failure {
                        manager.resume_work(key);
                    }
                }
                Ok::<_, String>(result)
            })
            .await
            .map_err(|e| e.to_string())?;
            if let Ok(previous) = recovered {
                install(previous);
            }
            Err(failure)
        }
    }
}

async fn finish_login(
    response: pixeval_mako::TokenResponse,
    generation: u64,
) -> Result<AccountList, String> {
    let account = Account::try_from(response.user.ok_or("认证响应缺少账号信息")?)?;
    if response.refresh_token.is_empty() {
        return Err("认证响应缺少刷新凭据".into());
    }
    change(Action::Login(account, response.refresh_token, generation)).await
}

/// Manages saved Pixiv profiles and their system-protected refresh credentials.
#[module]
pub struct MobileAccounts;

#[module]
impl MobileAccounts {
    /// Lists the locally saved display names without reading any credential.
    pub async fn list() -> Result<AccountList, String> {
        let root = root()?;
        blocking(move || Accounts::read(&root).map(AccountList::from))
            .await
            .map_err(|e| e.to_string())?
    }
    /// Verifies the supplied token with Pixiv before choosing its owner's profile.
    pub async fn login(refresh_token: String) -> Result<AccountList, String> {
        let token = refresh_token.trim();
        if token.is_empty() {
            return Err("请输入 Refresh Token".into());
        }
        let attempts = global::<LoginAttempt>().get_untracked().0;
        let generation = attempts.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
        browser::cancel();
        let response =
            async_compat::Compat::new(runtime().await?.verify_refresh_token(token.into())).await?;
        finish_login(response, generation).await
    }

    /// Opens one OS-scoped sign-in session, then exchanges its callback with the original verifier.
    pub async fn login_browser() -> Result<Option<AccountList>, String> {
        let attempts = global::<LoginAttempt>().get_untracked().0;
        let generation = attempts.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
        browser::cancel();
        let challenge = pixeval_native::app::api::auth::create_pkce_auth_params()?;
        let Some(callback) = browser::open(challenge.auth_url).await? else {
            return Ok(None);
        };
        if attempts.load(Ordering::SeqCst) != generation {
            return Ok(None);
        }
        let code = pixeval_native::app::mobile::mobile_oauth_code(callback)
            .ok_or("授权回调无效，请重新开始登录")?;
        let session = runtime().await?;
        if attempts.load(Ordering::SeqCst) != generation {
            return Ok(None);
        }
        let response = async_compat::Compat::new(
            session.verify_authorization_code(code, challenge.code_verifier),
        )
        .await?;
        drop(session);
        finish_login(response, generation).await.map(Some)
    }
    /// Discards an authentication response after the account page is dismissed.
    pub fn cancel_login(_cx: &mut ModuleCx) {
        browser::cancel();
        global::<LoginAttempt>()
            .get_untracked()
            .0
            .fetch_add(1, Ordering::SeqCst);
    }
    /// Opens a saved account's private files and restores its login.
    pub async fn switch(uid: String) -> Result<AccountList, String> {
        change(Action::Switch(uid.parse().map_err(|_| "账号 UID 无效")?)).await
    }
    /// Opens the original guest library while retaining saved logins.
    pub async fn guest() -> Result<AccountList, String> {
        change(Action::Guest).await
    }
    /// Removes the active login and returns to the guest library.
    pub async fn logout() -> Result<AccountList, String> {
        change(Action::Logout).await
    }
}
