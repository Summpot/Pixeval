use super::mobile::MobileRuntime;
use pixeval_mako::WorkEntry;
use pixeval_storage::{ArtworkPayload, ILLUSTRATION_SERIALIZE_KEY, NOVEL_SERIALIZE_KEY};

fn key(novel: bool, id: i64) -> String {
    let kind = if novel {
        NOVEL_SERIALIZE_KEY
    } else {
        ILLUSTRATION_SERIALIZE_KEY
    };
    format!("{kind}:{id}")
}

pub fn remember(session: &MobileRuntime, work: WorkEntry) -> Result<(), String> {
    session
        .storage()
        .history()
        .add_browse_history(ArtworkPayload::Work { entry: work })
        .map(|_| ())
        .map_err(|e| e.to_string())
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
