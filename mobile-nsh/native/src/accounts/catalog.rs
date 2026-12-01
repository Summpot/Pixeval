use pixeval_native::app::mobile::MobileDirectories;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::File;
use std::io::Write;
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub uid: NonZeroU64,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Accounts {
    pub active: Option<NonZeroU64>,
    pub saved: Vec<Account>,
}

impl Accounts {
    pub fn read(root: &Path) -> Result<Self, String> {
        let file = match File::open(root.join("mobile-accounts.json")) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => return Err(error.to_string()),
        };
        let accounts: Self = serde_json::from_reader(file).map_err(|_| "无法读取本机账号列表")?;
        let ids: HashSet<_> = accounts.saved.iter().map(|item| item.uid).collect();
        if ids.len() != accounts.saved.len()
            || accounts.active.is_some_and(|uid| !ids.contains(&uid))
        {
            return Err("本机账号列表不一致".into());
        }
        Ok(accounts)
    }

    pub fn write(&self, root: &Path) -> Result<(), String> {
        let mut file = tempfile::NamedTempFile::new_in(root).map_err(|e| e.to_string())?;
        serde_json::to_writer(file.as_file_mut(), self).map_err(|e| e.to_string())?;
        file.flush()
            .and_then(|_| file.as_file().sync_all())
            .map_err(|e| e.to_string())?;
        file.persist(root.join("mobile-accounts.json"))
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn remember(&mut self, mut account: Account) {
        if let Some(existing) = self.saved.iter_mut().find(|item| item.uid == account.uid) {
            if account.avatar.is_none() {
                account.avatar = existing.avatar.take();
            }
            *existing = account;
        } else {
            self.saved.push(account);
        }
    }
}

pub fn profile_root(root: &Path, uid: Option<NonZeroU64>) -> PathBuf {
    match uid {
        Some(id) => root.join("accounts").join(id.to_string()),
        None => root.to_owned(),
    }
}

pub fn directories(root: &Path, uid: Option<NonZeroU64>) -> MobileDirectories {
    let base = profile_root(root, uid);
    let path = |name: &str| base.join(name).display().to_string();
    MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_guest_paths_and_separates_every_account_directory() {
        let root = tempfile::tempdir().unwrap();
        let a = NonZeroU64::new(17).unwrap();
        let b = NonZeroU64::new(19).unwrap();
        let guest = directories(root.path(), None);
        assert_eq!(Path::new(&guest.downloads), root.path().join("downloads"));
        let first = directories(root.path(), Some(a));
        let second = directories(root.path(), Some(b));
        for (left, right) in [
            (&first.data, &second.data),
            (&first.cache, &second.cache),
            (&first.downloads, &second.downloads),
        ] {
            assert_ne!(left, right);
            assert!(Path::new(left).starts_with(root.path().join("accounts/17")));
        }
        let mut accounts = Accounts::read(root.path()).unwrap();
        accounts.remember(Account {
            uid: a,
            name: "One".into(),
            avatar: Some("https://i.pximg.net/user-profile/17.jpg".into()),
        });
        accounts.remember(Account {
            uid: b,
            name: "Two".into(),
            avatar: None,
        });
        accounts.remember(Account {
            uid: a,
            name: "Renamed".into(),
            avatar: None,
        });
        accounts.active = Some(b);
        accounts.write(root.path()).unwrap();
        let saved = Accounts::read(root.path()).unwrap();
        assert_eq!(saved.active, Some(b));
        assert_eq!(saved.saved.len(), 2);
        assert_eq!(saved.saved[0].name, "Renamed");
        assert_eq!(
            saved.saved[0].avatar.as_deref(),
            Some("https://i.pximg.net/user-profile/17.jpg")
        );
        assert_eq!(saved.saved[1].avatar, None);
        accounts.active = NonZeroU64::new(23);
        accounts.write(root.path()).unwrap();
        assert!(Accounts::read(root.path()).is_err());
    }
}
