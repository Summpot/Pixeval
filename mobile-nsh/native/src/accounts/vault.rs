use std::num::NonZeroU64;

#[cfg(any(target_os = "ios", target_os = "android"))]
const SERVICE: &str = "io.github.pixeval.nativeshell.pixiv-refresh";

pub trait TokenVault: Send + Sync {
    fn read(&self, uid: NonZeroU64) -> Result<Option<String>, String>;
    fn write(&self, uid: NonZeroU64, token: &str) -> Result<(), String>;
    fn remove(&self, uid: NonZeroU64) -> Result<(), String>;
}

pub struct PlatformVault;

#[cfg(target_os = "android")]
mod platform {
    use super::*;
    use keyring_core::{CredentialStore, Entry, Error};
    use std::sync::{Arc, Mutex};

    // Multiple entries and binder worker threads use the same named Android store.
    static STORE: Mutex<Option<Arc<CredentialStore>>> = Mutex::new(None);

    fn entry(uid: NonZeroU64) -> Result<Entry, String> {
        let mut guard = STORE.lock().map_err(|_| "无法打开系统凭据存储")?;
        if guard.is_none() {
            let settings = [("name", "PixevalAccounts")].into_iter().collect();
            let store = android_native_keyring_store::Store::new_with_configuration(&settings)
                .map_err(|_| "无法打开 Android Keystore")?;
            *guard = Some(store);
        }
        Entry::new_in_store(guard.as_ref().unwrap(), SERVICE, &uid.to_string())
            .map_err(|_| "无法打开账号凭据".into())
    }

    impl TokenVault for PlatformVault {
        fn read(&self, uid: NonZeroU64) -> Result<Option<String>, String> {
            match entry(uid)?.get_password() {
                Ok(token) => Ok(Some(token)),
                Err(Error::NoEntry) => Ok(None),
                Err(_) => Err("无法从 Android Keystore 读取凭据".into()),
            }
        }
        fn write(&self, uid: NonZeroU64, token: &str) -> Result<(), String> {
            entry(uid)?
                .set_password(token)
                .map_err(|_| "无法保存 Android 账号凭据".into())
        }
        fn remove(&self, uid: NonZeroU64) -> Result<(), String> {
            match entry(uid)?.delete_credential() {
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
        fn read(&self, uid: NonZeroU64) -> Result<Option<String>, String> {
            match get_generic_password(SERVICE, &uid.to_string()) {
                Ok(bytes) => String::from_utf8(bytes)
                    .map(Some)
                    .map_err(|_| "账号凭据不可读取".into()),
                Err(e) if e.code() == errSecItemNotFound => Ok(None),
                Err(_) => Err("无法从 iOS 钥匙串读取凭据".into()),
            }
        }
        fn write(&self, uid: NonZeroU64, token: &str) -> Result<(), String> {
            set_generic_password(SERVICE, &uid.to_string(), token.as_bytes())
                .map_err(|_| "无法保存 iOS 钥匙串凭据".into())
        }
        fn remove(&self, uid: NonZeroU64) -> Result<(), String> {
            match delete_generic_password(SERVICE, &uid.to_string()) {
                Ok(()) => Ok(()),
                Err(e) if e.code() == errSecItemNotFound => Ok(()),
                Err(_) => Err("无法删除 iOS 钥匙串凭据".into()),
            }
        }
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
impl TokenVault for PlatformVault {
    fn read(&self, _: NonZeroU64) -> Result<Option<String>, String> {
        Err("此宿主未提供移动系统凭据存储".into())
    }
    fn write(&self, _: NonZeroU64, _: &str) -> Result<(), String> {
        Err("此宿主未提供移动系统凭据存储".into())
    }
    fn remove(&self, _: NonZeroU64) -> Result<(), String> {
        Err("此宿主未提供移动系统凭据存储".into())
    }
}
