use crate::accounts::{edit_profile, epoch, share_root};
use nsh_core::prelude::*;
use serde_json::json;
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Default)]
struct Log {
    owner: u64,
    entries: VecDeque<(u64, String)>,
}
#[derive(Default, Clone)]
struct Events(Arc<Mutex<Log>>);

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn push(log: &mut Log, owner: u64, kind: &str) {
    if log.owner != owner {
        log.entries.clear();
        log.owner = owner;
    }
    if !matches!(
        kind,
        "active"
            | "inactive"
            | "background"
            | "runtime-open"
            | "file-saved"
            | "file-save-cancelled"
            | "file-action-failed"
            | "settings-applied"
    ) {
        return;
    }
    if log.entries.len() == 48 {
        log.entries.pop_front();
    }
    log.entries.push_back((now(), kind.to_owned()));
}
fn snapshot(owner: u64) -> Vec<(u64, String)> {
    let events = global::<Events>().get_untracked();
    let log = events.0.lock().unwrap_or_else(|e| e.into_inner());
    if log.owner == owner {
        log.entries.iter().cloned().collect()
    } else {
        Vec::new()
    }
}
pub(super) fn record(kind: &str) {
    let events = global::<Events>().get_untracked();
    let mut log = events.0.lock().unwrap_or_else(|e| e.into_inner());
    push(&mut log, epoch(), kind);
}
async fn report(owner: u64) -> Result<String, String> {
    let entries = snapshot(owner);
    edit_profile(owner, move |rt| {
        let mut states = BTreeMap::new();
        for item in rt.downloads().current_page_snapshot().ordinary_items {
            *states.entry(format!("{:?}", item.state)).or_insert(0u32) += 1;
        }
        let cache = rt.cache().stats();
        serde_json::to_string_pretty(&json!({
            "schema":1,"created_unix":now(),"native_version":env!("CARGO_PKG_VERSION"),
            "os":std::env::consts::OS,"arch":std::env::consts::ARCH,
            "ordinary_downloads_by_state":states,"memory_cache_entries":cache.entry_count,
            "configured_cache_bytes":cache.total_allocated_bytes,"process_events":entries
        }))
        .map_err(|_| "无法生成诊断日志".into())
    })
    .await
}
/// Holds the exact preview available for export in the current profile.
#[derive(Clone, Default)]
struct LastReport(Option<(u64, String, Arc<String>)>);

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct Report {
    pub id: String,
    pub text: String,
}

/// Exposes a bounded, profile-scoped event log and aggregate counters.
#[module]
pub struct Diagnostics;
#[module]
impl Diagnostics {
    /// Reads the project's latest stable release when the user opens the online notes.
    pub async fn latest_release() -> Result<Option<String>, String> {
        let owner = epoch();
        let options = crate::runtime().await?.preferences().github_network();
        let github = pixeval_update::GithubClient::new(Some(options));
        let releases = async_compat::Compat::new(async {
            tokio::time::timeout(std::time::Duration::from_secs(25), github.published_notes())
                .await
                .map_err(|_| "GitHub 请求超时")?
                .map_err(|e| e.to_string())
        })
        .await?;
        if epoch() != owner {
            return Err("资料已切换".into());
        }
        Ok(releases.into_iter().next().map(|release| {
            format!("{} · {}\n\n{}", release.tag_name, release.title, release.release_notes)
        }))
    }

    /// Version of the Pixeval Native Shell crate used by the installed package.
    pub fn native_version() -> String {
        env!("CARGO_PKG_VERSION").into()
    }
    /// Full project license included in the installed app.
    pub fn license() -> String {
        include_str!("../../../LICENSE").to_owned()
    }
    /// License shipped with the offline novel typeface.
    pub fn font_license() -> String {
        include_str!("../../../src/Pixeval/Assets/Fonts/Noto-CJK-LICENSE.txt").to_owned()
    }
    /// Records only recognized event types. Event arguments never enter the report.
    pub async fn event(kind: String) {
        record(&kind);
    }
    /// Reads the diagnostic report without writing or sending it.
    pub async fn preview() -> Result<Report, String> {
        let owner = epoch();
        let text = report(owner).await?;
        if epoch() != owner {
            return Err("资料已切换".into());
        }
        let id = crate::layout_file::digest(&text);
        global::<LastReport>().set(LastReport(Some((
            owner,
            id.clone(),
            Arc::new(text.clone()),
        ))));
        Ok(Report { id, text })
    }
    /// Stages the current report only for an explicit system export.
    pub async fn export_file(id: String) -> Result<String, String> {
        let owner = epoch();
        let root = share_root()?;
        let (saved_owner, expected, data) = global::<LastReport>()
            .get_untracked()
            .0
            .ok_or("请先查看诊断日志")?;
        if saved_owner != owner || id != expected {
            return Err("日志预览已失效，请重新查看".into());
        }
        edit_profile(owner, move |_| {
            crate::shared_page::publish(
                &root,
                &expected,
                "pixeval-diagnostics.json",
                data.as_bytes(),
            )
        })
        .await
    }
}
#[test]
fn log_is_bounded_rejects_free_text_and_clears_across_owners() {
    let mut log = Log::default();
    for _ in 0..62 {
        push(&mut log, 2, "active");
    }
    push(&mut log, 2, "https://example.invalid/private?token=fixture");
    assert_eq!(log.entries.len(), 48);
    assert!(log.entries.iter().all(|(_, s)| s == "active"));
    push(&mut log, 3, "background");
    assert_eq!(log.entries.len(), 1);
    assert_eq!(log.entries[0].1, "background");
}
