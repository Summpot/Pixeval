use std::num::NonZeroU64;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Secret {
    Refresh,
    Cookie,
    SauceNao,
}

#[cfg(any(target_os = "ios", target_os = "android"))]
impl Secret {
    fn service(self) -> &'static str {
        match self {
            Self::Refresh => "io.github.pixeval.nativeshell.pixiv-refresh",
            Self::Cookie => "io.github.pixeval.nativeshell.pixiv-cookie",
            Self::SauceNao => "io.github.pixeval.nativeshell.saucenao",
        }
    }
}

pub trait TokenVault: Send + Sync {
    fn get(&self, uid: Option<NonZeroU64>, secret: Secret) -> Result<Option<String>, String>;
    fn set(&self, uid: Option<NonZeroU64>, secret: Secret, value: &str) -> Result<(), String>;
    fn delete(&self, uid: Option<NonZeroU64>, secret: Secret) -> Result<(), String>;

    fn read(&self, uid: NonZeroU64) -> Result<Option<String>, String> {
        self.get(Some(uid), Secret::Refresh)
    }
    fn write(&self, uid: NonZeroU64, token: &str) -> Result<(), String> {
        self.set(Some(uid), Secret::Refresh, token)
    }
    fn remove(&self, uid: NonZeroU64) -> Result<(), String> {
        self.delete(Some(uid), Secret::Refresh)
    }
}

pub struct PlatformVault;

#[cfg(any(target_os = "ios", target_os = "android"))]
fn profile_key(uid: Option<NonZeroU64>) -> String {
    uid.map(|id| id.to_string()).unwrap_or_else(|| "guest".to_owned())
}

#[cfg(target_os = "android")]
mod platform {
    use super::*;
    use keyring_core::{CredentialStore, Entry, Error};
    use std::sync::{Arc, Mutex};

    // Multiple entries and binder worker threads use the same named Android store.
    static STORE: Mutex<Option<Arc<CredentialStore>>> = Mutex::new(None);

    fn entry(uid: Option<NonZeroU64>, secret: Secret) -> Result<Entry, String> {
        let mut guard = STORE.lock().map_err(|_| "无法打开系统凭据存储")?;
        if guard.is_none() {
            let settings = [("name", "PixevalAccounts")].into_iter().collect();
            let store = android_native_keyring_store::Store::new_with_configuration(&settings)
                .map_err(|_| "无法打开 Android Keystore")?;
            *guard = Some(store);
        }
        Entry::new_in_store(guard.as_ref().unwrap(), secret.service(), &profile_key(uid))
            .map_err(|_| "无法打开账号凭据".into())
    }

    impl TokenVault for PlatformVault {
        fn get(&self, uid: Option<NonZeroU64>, secret: Secret) -> Result<Option<String>, String> {
            match entry(uid, secret)?.get_password() {
                Ok(token) => Ok(Some(token)),
                Err(Error::NoEntry) => Ok(None),
                Err(_) => Err("无法从 Android Keystore 读取凭据".into()),
            }
        }
        fn set(&self, uid: Option<NonZeroU64>, secret: Secret, token: &str) -> Result<(), String> {
            entry(uid, secret)?
                .set_password(token)
                .map_err(|_| "无法保存 Android 账号凭据".into())
        }
        fn delete(&self, uid: Option<NonZeroU64>, secret: Secret) -> Result<(), String> {
            match entry(uid, secret)?.delete_credential() {
                Ok(()) | Err(Error::NoEntry) => Ok(()),
                Err(_) => Err("无法删除 Android 账号凭据".into()),
            }
        }
    }
}

#[cfg(target_os = "ios")]
mod platform {
    use super::*;
    use security_framework::passwords::{
        delete_generic_password, get_generic_password, set_generic_password,
    };
    use security_framework_sys::base::errSecItemNotFound;

    impl TokenVault for PlatformVault {
        fn get(&self, uid: Option<NonZeroU64>, secret: Secret) -> Result<Option<String>, String> {
            match get_generic_password(secret.service(), &profile_key(uid)) {
                Ok(bytes) => String::from_utf8(bytes)
                    .map(Some)
                    .map_err(|_| "账号凭据不可读取".into()),
                Err(e) if e.code() == errSecItemNotFound => Ok(None),
                Err(_) => Err("无法从 iOS 钥匙串读取凭据".into()),
            }
        }
        fn set(&self, uid: Option<NonZeroU64>, secret: Secret, token: &str) -> Result<(), String> {
            set_generic_password(secret.service(), &profile_key(uid), token.as_bytes())
                .map_err(|_| "无法保存 iOS 钥匙串凭据".into())
        }
        fn delete(&self, uid: Option<NonZeroU64>, secret: Secret) -> Result<(), String> {
            match delete_generic_password(secret.service(), &profile_key(uid)) {
                Ok(()) => Ok(()),
                Err(e) if e.code() == errSecItemNotFound => Ok(()),
                Err(_) => Err("无法删除 iOS 钥匙串凭据".into()),
            }
        }
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
impl TokenVault for PlatformVault {
    fn get(&self, _: Option<NonZeroU64>, _: Secret) -> Result<Option<String>, String> {
        Err("此宿主未提供移动系统凭据存储".into())
    }
    fn set(&self, _: Option<NonZeroU64>, _: Secret, _: &str) -> Result<(), String> {
        Err("此宿主未提供移动系统凭据存储".into())
    }
    fn delete(&self, _: Option<NonZeroU64>, _: Secret) -> Result<(), String> {
        Err("此宿主未提供移动系统凭据存储".into())
    }
}
