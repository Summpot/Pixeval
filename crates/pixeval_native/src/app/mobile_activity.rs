use super::mobile::MobileRuntime;
use pixeval_mako::WorkEntry;
use pixeval_storage::{ArtworkPayload, ILLUSTRATION_SERIALIZE_KEY, NOVEL_SERIALIZE_KEY};
use std::path::{Component, Path};

/// Plans an ordinary download with the profile's macro, formats and private destination.
pub fn enqueue(session: &MobileRuntime, entry: WorkEntry) -> Result<bool, String> {
    let (novel, payload) = match entry {
        WorkEntry::Illust { illustration } => (false, serde_json::to_string(&illustration)),
        WorkEntry::NovelWork { novel } => (true, serde_json::to_string(&novel)),
    };
    let payload = payload.map_err(|_| "无法读取作品元数据")?;
    let base = session.directories().downloads;
    let pattern = session.preferences().download_path_macro;
    let manager = session.downloads();
    let probe = manager.plan_pixiv_probe(
        payload.clone(),
        novel,
        -1,
        pattern.clone(),
        base.clone(),
        0,
        String::new(),
    );
    let valid = |p: &str| {
        Path::new(p).strip_prefix(&base).is_ok_and(|relative| {
            !relative.as_os_str().is_empty()
                && relative
                    .components()
                    .all(|c| matches!(c, Component::Normal(_)))
        })
    };
    if !valid(&probe.destination) || !probe.probe_paths.iter().all(|p| valid(p)) {
        return Err("无法在当前资料的下载目录内生成文件路径".into());
    }
    if manager
        .current_page_snapshot()
        .ordinary_items
        .iter()
        .any(|item| {
            item.key.destination == probe.destination
                && matches!(
                    item.state,
                    pixeval_download::DownloadState::Queued
                        | pixeval_download::DownloadState::Running
                        | pixeval_download::DownloadState::Pending
                        | pixeval_download::DownloadState::Paused
                )
        })
    {
        return Ok(false);
    }
    if manager
        .enqueue_pixiv(payload, novel, -1, pattern, base, 0, String::new())
        .is_empty()
    {
        return Err("无法创建下载任务".into());
    }
    Ok(true)
}

fn key(novel: bool, id: i64) -> String {
    let kind = if novel {
        NOVEL_SERIALIZE_KEY
    } else {
        ILLUSTRATION_SERIALIZE_KEY
    };
    format!("{kind}:{id}")
}

pub fn saved(session: &MobileRuntime, novel: bool, id: i64) -> Result<bool, String> {
    session
        .storage()
        .watch_later()
        .contains_watch_later(key(novel, id))
        .map_err(|e| e.to_string())
}

pub fn set_saved(session: &MobileRuntime, novel: bool, id: i64, keep: bool) -> Result<(), String> {
    let db = session.storage();
    let key = key(novel, id);
    if keep {
        if db
            .watch_later()
            .contains_watch_later(key.clone())
            .map_err(|e| e.to_string())?
        {
            return Ok(());
        }
        let payload = db
            .history()
            .get_browse_history_by_work_key(key)
            .map_err(|e| e.to_string())?
            .and_then(|row| row.payload)
            .ok_or("请先读取作品资料")?;
        db.watch_later()
            .add_watch_later(payload)
            .map_err(|e| e.to_string())?;
    } else {
        db.watch_later()
            .remove_watch_later(key)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn page(
    session: &MobileRuntime,
    later: bool,
    after: Option<i64>,
) -> Result<(Vec<WorkEntry>, Option<i64>), String> {
    let db = session.storage();
    let rows: Vec<_> = if later {
        db.watch_later()
            .stream_watch_later_cursor(after, 41)
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|row| (row.history_entry_id, row.payload))
            .collect()
    } else {
        db.history()
            .stream_browse_history_cursor(after, 41)
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|row| (row.history_entry_id, row.payload))
            .collect()
    };
    let cursor = (rows.len() > 40).then(|| rows[39].0);
    let works = rows
        .into_iter()
        .take(40)
        .filter_map(|(_, payload)| match payload {
            Some(ArtworkPayload::Work { entry }) => Some(entry),
            _ => None,
        })
        .collect();
    Ok((works, cursor))
}
