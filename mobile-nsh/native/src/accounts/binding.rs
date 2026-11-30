use super::vault::TokenVault;
use pixeval_mako::TokenResponse;
use pixeval_native::app::mobile::MobileCredentials;
use std::num::NonZeroU64;
use std::sync::{Arc, Mutex};

struct State {
    retired: bool,
    token: Option<String>,
}

pub struct Binding {
    uid: NonZeroU64,
    vault: Arc<dyn TokenVault>,
    state: Mutex<State>,
}

impl Binding {
    pub fn new(uid: NonZeroU64, vault: Arc<dyn TokenVault>, token: String) -> Self {
        Self {
            uid,
            vault,
            state: Mutex::new(State {
                retired: false,
                token: Some(token),
            }),
        }
    }

    /// Serializes the last write with logout and rejects callbacks arriving later.
    pub fn retire(&self) -> Result<(), String> {
        let mut state = self.state.lock().map_err(|_| "账号状态不可用")?;
        state.retired = true;
        state.token = None;
        Ok(())
    }

    pub fn set_cookie(&self, value: Option<&str>) -> Result<(), String> {
        let state = self.state.lock().map_err(|_| "账号状态不可用")?;
        if state.retired || state.token.is_none() { return Err("账号需要重新登录".into()); }
        let kind = super::vault::Secret::Cookie;
        if let Some(value) = value { self.vault.set(Some(self.uid), kind, value) }
        else { self.vault.delete(Some(self.uid), kind) }
    }
}

impl MobileCredentials for Binding {
    fn account_id(&self) -> Option<i64> {
        let state = self.state.lock().ok()?;
        if state.retired || state.token.is_none() { return None; }
        i64::try_from(self.uid.get()).ok()
    }

    fn store(&self, response: &TokenResponse) -> Result<(), String> {
        let mut state = self.state.lock().map_err(|_| "账号状态不可用")?;
        if state.retired {
            return Err("账号已切换".into());
        }
        if response.refresh_token.is_empty()
            || response
                .user
                .as_ref()
                .is_some_and(|u| u.id.parse() != Ok(self.uid))
        {
            return Err("刷新凭据与当前账号不匹配".into());
        }
        if state.token.as_deref() != Some(&response.refresh_token) {
            self.vault.write(self.uid, &response.refresh_token)?;
            state.token = Some(response.refresh_token.clone());
        }
        Ok(())
    }

    fn invalidate(&self) -> Result<(), String> {
        let mut state = self.state.lock().map_err(|_| "账号状态不可用")?;
        if !state.retired {
            self.vault.remove(self.uid)?;
            state.token = None;
        }
        Ok(())
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use super::super::vault::Secret;
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[derive(Default)]
    pub(in crate::accounts) struct Vault {
        entries: Mutex<BTreeMap<(Option<NonZeroU64>, Secret), String>>,
        reject: AtomicBool,
    }

    impl TokenVault for Vault {
        fn get(&self, uid: Option<NonZeroU64>, secret: Secret) -> Result<Option<String>, String> {
            Ok(self.entries.lock().unwrap().get(&(uid, secret)).cloned())
        }
        fn set(&self, uid: Option<NonZeroU64>, secret: Secret, token: &str) -> Result<(), String> {
            if self.reject.load(Ordering::SeqCst) {
                return Err("storage unavailable".into());
            }
            self.entries.lock().unwrap().insert((uid, secret), token.to_owned());
            Ok(())
        }
        fn delete(&self, uid: Option<NonZeroU64>, secret: Secret) -> Result<(), String> {
            self.entries.lock().unwrap().remove(&(uid, secret));
            Ok(())
        }
    }

    fn rotated(uid: NonZeroU64, token: &str) -> TokenResponse {
        TokenResponse {
            refresh_token: token.into(),
            user: Some(pixeval_mako::TokenUser {
                id: uid.to_string(),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn late_refresh_and_invalidation_cannot_overwrite_a_reopened_profile() {
        let vault = Arc::new(Vault::default());
        let a = NonZeroU64::new(21).unwrap();
        let b = NonZeroU64::new(35).unwrap();
        let session = Binding::new(a, vault.clone(), "initial".into());
        vault.write(a, "initial").unwrap();
        vault.write(b, "other").unwrap();
        assert!(session.store(&rotated(b, "wrong-owner")).is_err());
        assert_eq!(vault.read(a).unwrap().as_deref(), Some("initial"));
        vault.reject.store(true, Ordering::SeqCst);
        assert!(session.store(&rotated(a, "rotated")).is_err());
        vault.reject.store(false, Ordering::SeqCst);
        session.store(&rotated(a, "rotated")).unwrap();
        session.retire().unwrap();
        let reopened = Binding::new(a, vault.clone(), vault.read(a).unwrap().unwrap());
        reopened.store(&rotated(a, "new-session")).unwrap();
        assert!(session.store(&rotated(a, "late")).is_err());
        session.invalidate().unwrap();
        assert_eq!(vault.read(a).unwrap().as_deref(), Some("new-session"));
        reopened.invalidate().unwrap();
        assert_eq!(vault.read(a).unwrap(), None);
        assert_eq!(vault.read(b).unwrap().as_deref(), Some("other"));
    }
}
