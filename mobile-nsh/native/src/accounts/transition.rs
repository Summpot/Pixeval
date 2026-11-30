use super::catalog::{Account, Accounts};
use super::vault::{Secret, TokenVault};
use super::{AccountList, Loaded, load};
use std::num::NonZeroU64;
use std::path::Path;
use std::sync::Arc;

pub(super) enum Action {
    Login(Account, String, u64),
    Switch(NonZeroU64),
    Guest,
    Logout,
}

pub(super) struct Transition {
    accounts: Accounts,
    token: Option<String>,
    forget: Option<ForgottenAccount>,
    login: bool,
    new_uid: bool,
}

struct ForgottenAccount {
    uid: NonZeroU64,
    token: Option<String>,
    cookie: Option<String>,
}

impl Transition {
    pub(super) fn prepare(
        base: &Path,
        action: Action,
        vault: &dyn TokenVault,
    ) -> Result<Self, String> {
        let mut accounts = Accounts::read(base)?;
        let mut forget = None;
        let mut new_uid = false;
        let login = matches!(&action, Action::Login(..));
        let token = match action {
            Action::Login(account, token, _) => {
                new_uid = !accounts.saved.iter().any(|item| item.uid == account.uid);
                accounts.active = Some(account.uid);
                accounts.remember(account);
                Some(token)
            }
            Action::Switch(uid) => {
                if !accounts.saved.iter().any(|item| item.uid == uid) {
                    return Err("账号未保存".into());
                }
                accounts.active = Some(uid);
                Some(vault.read(uid)?.ok_or("此账号需要重新登录")?)
            }
            Action::Guest => {
                accounts.active = None;
                None
            }
            Action::Logout => {
                let uid = accounts.active.take().ok_or("当前未登录")?;
                accounts.saved.retain(|item| item.uid != uid);
                forget = Some(ForgottenAccount {
                    uid,
                    token: vault.read(uid)?,
                    cookie: vault.get(uid, Secret::Cookie)?,
                });
                None
            }
        };
        Ok(Self {
            accounts,
            token,
            forget,
            login,
            new_uid,
        })
    }

    pub(super) fn activate(
        self,
        base: &Path,
        vault: Arc<dyn TokenVault>,
    ) -> Result<(Loaded, AccountList), String> {
        let target = self.accounts.active;
        let loaded = load(base, target, self.token.clone(), vault.clone(), true)?;
        if self.login
            && let (Some(uid), Some(token)) = (target, self.token.as_deref())
        {
            vault.write(uid, token)?;
        }
        if let Some(account) = &self.forget {
            vault.delete(account.uid, Secret::Cookie)?;
            if let Err(error) = vault.remove(account.uid) {
                if let Some(cookie) = &account.cookie {
                    vault.set(account.uid, Secret::Cookie, cookie)?;
                }
                return Err(error);
            }
        }
        if let Err(error) = self.accounts.write(base) {
            if let Some(account) = self.forget {
                if let Some(token) = &account.token {
                    vault.write(account.uid, token)?;
                }
                if let Some(cookie) = &account.cookie {
                    vault.set(account.uid, Secret::Cookie, cookie)?;
                }
            }
            if let Some(uid) = target.filter(|_| self.new_uid) {
                vault.remove(uid)?;
            }
            return Err(error);
        }
        Ok((loaded, self.accounts.into()))
    }
}
