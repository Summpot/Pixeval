use super::{edit_profile, epoch, platform, scope, share_root};
use crate::document_export::open_source;
use nsh_core::prelude::*;
use pixeval_download::DownloadTaskKey;
use pixeval_native::app::mobile::MobileRuntime;
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};
use tokio::sync::watch;

struct Ledger(Connection);

impl Ledger {
    fn open(profile: &Path) -> Result<Self, String> {
        let conn = Connection::open(profile.join("folder-publications.sqlite3"))
            .map_err(|e| e.to_string())?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS completed (
            tree TEXT NOT NULL, path TEXT NOT NULL, stamp TEXT NOT NULL,
            PRIMARY KEY(tree, path)) WITHOUT ROWID;",
        )
        .map_err(|e| e.to_string())?;
        Ok(Self(conn))
    }

    fn matches(&self, tree: &str, path: &str, stamp: &str) -> Result<bool, String> {
        let prior: Option<String> = self
            .0
            .query_row(
                "SELECT stamp FROM completed WHERE tree=?1 AND path=?2",
                params![tree, path],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(prior.as_deref() == Some(stamp))
    }

    fn record(&self, tree: &str, path: &str, stamp: &str) -> Result<(), String> {
        self.0
            .execute(
                "INSERT OR REPLACE INTO completed VALUES(?1,?2,?3)",
                params![tree, path, stamp],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

fn publish(
    rt: &MobileRuntime,
    tree: &str,
    item: &DownloadTaskKey,
    file: &str,
    shared: &Path,
) -> Result<(), String> {
    let profile = scope(rt);
    // Recheck the grant after waiting for the profile lock. A user may choose
    // a new directory or turn off automatic saves between two manga pages.
    if platform::automatic_tree(&profile)? != tree {
        return Err("自动保存设置已改变".into());
    }
    let directories = rt.directories();
    let root = PathBuf::from(&directories.downloads)
        .canonicalize()
        .map_err(|_| "下载目录不可用")?;
    let path = root.join(file);
    if !rt
        .downloads()
        .completed_output_files(item, &root)?
        .contains(&path)
    {
        return Err("队列成品已改变".into());
    }
    let mut source = open_source(&path, &root, shared)?;
    let stat = source.source.metadata().map_err(|_| "无法读取成品信息")?;
    let modified = stat
        .modified()
        .ok()
        .and_then(|v| v.duration_since(UNIX_EPOCH).ok())
        .ok_or("文件时间不可用")?;
    let stamp = format!("{}:{}", stat.len(), modified.as_nanos());
    let tree_id = hex::encode(Sha256::digest(tree.as_bytes()));
    let ledger = Ledger::open(Path::new(&directories.data))?;
    if !ledger.matches(&tree_id, file, &stamp)? {
        source.name = file.to_string();
        platform::publish(&profile, source, rt.preferences().overwrite)?;
        ledger.record(&tree_id, file, &stamp)?;
    }
    Ok(())
}

async fn save_item(
    owner: u64,
    tree: &str,
    key: DownloadTaskKey,
    stopped: &watch::Receiver<bool>,
) -> Result<(), String> {
    let item = key.clone();
    let files = edit_profile(owner, move |rt| {
        let root = PathBuf::from(rt.directories().downloads)
            .canonicalize()
            .map_err(|_| "下载目录不可用")?;
        rt.downloads()
            .completed_output_files(&item, &root)?
            .into_iter()
            .map(|p| {
                p.strip_prefix(&root)
                    .ok()
                    .and_then(Path::to_str)
                    .map(str::to_owned)
                    .ok_or_else(|| "无效的下载路径".to_owned())
            })
            .collect::<Result<Vec<_>, _>>()
    })
    .await?;
    for file in files {
        if *stopped.borrow() || epoch() != owner {
            break;
        }
        let shared = share_root()?;
        let (item, tree) = (key.clone(), tree.to_owned());
        edit_profile(owner, move |rt| publish(rt, &tree, &item, &file, &shared)).await?;
    }
    Ok(())
}

pub(super) fn observe(listener: Callback<String>, cx: CallCx<'_>) -> Stop {
    let (stop, mut stopped) = watch::channel(false);
    cx.start(async move {
        if crate::runtime().await.is_err() {
            return;
        };
        let mut account = crate::accounts::observe_epoch();
        let owner = epoch();
        let (tree, manager) = match edit_profile(owner, |rt| {
            Ok((platform::automatic_tree(&scope(rt))?, rt.downloads()))
        })
        .await
        {
            Ok((tree, manager)) if !tree.is_empty() => (tree, manager),
            Ok(_) => return,
            Err(error) => {
                listener.post(error);
                return;
            }
        };
        if epoch() != owner || *stopped.borrow() {
            return;
        }
        let mut changes = crate::queue::subscribe(&manager);
        let mut attempted = HashSet::new();
        loop {
            changes.borrow_and_update();
            let completed = manager.completed_generations();
            let current: HashSet<_> = completed.iter().cloned().collect();
            attempted.retain(|entry| current.contains(entry));
            for (key, generation) in completed {
                if *stopped.borrow() || epoch() != owner {
                    return;
                }
                if attempted.insert((key.clone(), generation))
                    && let Err(error) = save_item(owner, &tree, key, &stopped).await
                {
                    listener.post(error);
                }
            }
            tokio::select! {
                _ = account.changed() => break,
                _ = stopped.changed() => break,
                change = changes.changed() => if change.is_err() { break; }
            }
        }
    });
    Stop::new(move || {
        let _ = stop.send(true);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reopening_preserves_each_tree_and_only_the_recorded_file_version() {
        let root = tempfile::tempdir().unwrap();
        let ledger = Ledger::open(root.path()).unwrap();
        ledger.record("tree-a", "work/page.png", "123:1").unwrap();
        drop(ledger);
        let ledger = Ledger::open(root.path()).unwrap();
        assert!(ledger.matches("tree-a", "work/page.png", "123:1").unwrap());
        assert!(!ledger.matches("tree-b", "work/page.png", "123:1").unwrap());
        assert!(!ledger.matches("tree-a", "work/page.png", "123:2").unwrap());
        ledger.record("tree-a", "work/page.png", "123:2").unwrap();
        assert!(ledger.matches("tree-a", "work/page.png", "123:2").unwrap());
    }
}
