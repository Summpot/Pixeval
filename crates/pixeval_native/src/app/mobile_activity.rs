use super::mobile::MobileRuntime;
use pixeval_mako::WorkEntry;
use pixeval_storage::{ArtworkPayload, ILLUSTRATION_SERIALIZE_KEY, NOVEL_SERIALIZE_KEY};
use std::path::{Component, Path};

/// Plans an ordinary download with the profile's macro, formats and private destination.
pub fn enqueue(session: &MobileRuntime, entry: WorkEntry) -> Result<bool, String> {
    let (novel, id, payload) = match entry {
        WorkEntry::Illust { illustration } => {
            (false, illustration.id, serde_json::to_string(&illustration))
        }
        WorkEntry::NovelWork { novel } => (true, novel.id, serde_json::to_string(&novel)),
    };
    let payload = payload.map_err(|_| "无法读取作品元数据")?;
    enqueue_payload(session, &payload, novel, id, -1, None)
}

/// Returns the selected page numbers that could not be queued. Numbers are one-based in the UI.
pub fn enqueue_pages(
    session: &MobileRuntime,
    art: pixeval_mako::Illustration,
    mut pages: Vec<u32>,
) -> Result<(u32, Vec<u32>, String), String> {
    let count = art.meta_pages.len();
    pages.sort_unstable();
    pages.dedup();
    if art.illust_type.is_ugoira()
        || count < 2
        || pages.is_empty()
        || pages.iter().any(|p| *p == 0 || *p as usize > count)
    {
        return Err("所选页不在这部作品中".into());
    }
    let payload = serde_json::to_string(&art).map_err(|_| "无法读取作品元数据")?;
    let opts = session.preferences();
    let manager = session.downloads();
    let base = session.directories().downloads;
    let probe = |index| {
        manager
            .plan_pixiv_probe(
                payload.clone(),
                false,
                index,
                opts.download_path_macro.clone(),
                base.clone(),
                0,
                String::new(),
            )
            .destination
    };
    if probe(0) == probe(1) {
        return Err("当前命名规则未区分页码，请在下载路径宏中加入 @{pic_set_index}".into());
    }
    let whole = probe(-1);
    let mut added = 0;
    let mut failed = Vec::new();
    let mut first_error = String::new();
    for page in pages {
        match enqueue_payload(
            session,
            &payload,
            false,
            art.id,
            (page - 1) as i32,
            Some(&whole),
        ) {
            Ok(true) => added += 1,
            Ok(false) => {}
            Err(error) => {
                failed.push(page);
                if first_error.is_empty() {
                    first_error = error;
                }
            }
        }
    }
    Ok((added, failed, first_error))
}

fn enqueue_payload(
    session: &MobileRuntime,
    payload: &str,
    novel: bool,
    id: i64,
    page: i32,
    whole: Option<&str>,
) -> Result<bool, String> {
    let base = session.directories().downloads;
    let pattern = session.preferences().download_path_macro;
    let manager = session.downloads();
    let probe = manager.plan_pixiv_probe(
        payload.to_owned(),
        novel,
        page,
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
    let work_uri = format!("pixeval://{}/{id}", if novel { "novel" } else { "illust" });
    for item in manager.current_page_snapshot().ordinary_items {
        if !matches!(
            item.state,
            pixeval_download::DownloadState::Queued
                | pixeval_download::DownloadState::Running
                | pixeval_download::DownloadState::Pending
                | pixeval_download::DownloadState::Paused
        ) {
            continue;
        }
        if item.key.destination == probe.destination {
            return if item.app_uri == work_uri {
                Ok(false)
            } else {
                Err("其他作品正在写入同一下载路径".into())
            };
        }
        if !novel && item.app_uri == work_uri {
            if whole == Some(item.key.destination.as_str()) {
                return Err("整部作品正在下载，请在完成后加入所选页".into());
            }
            if page < 0 {
                return Err("此作品有页面正在下载，请在完成后加入整部作品".into());
            }
        }
    }
    if manager
        .enqueue_pixiv(
            payload.to_owned(),
            novel,
            page,
            pattern,
            base,
            0,
            String::new(),
        )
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
