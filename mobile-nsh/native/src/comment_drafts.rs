use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::comments::Thread;

fn path(root: &Path, thread: &Thread) -> Result<PathBuf, String> {
    let (novel, work, parent) = thread.identity()?;
    let kind = if novel { "novel" } else { "art" };
    Ok(root
        .join("comment-drafts")
        .join(format!("{kind}-{work}-{}.txt", parent.unwrap_or(0))))
}

pub(crate) fn pending(root: &Path, thread: &Thread) -> Result<bool, String> {
    path(root, thread)?
        .with_extension("sending")
        .try_exists()
        .map_err(|_| "comments.ReadStatus".into())
}

pub(crate) fn begin(root: &Path, thread: &Thread) -> Result<std::fs::File, String> {
    let dest = path(root, thread)?.with_extension("sending");
    std::fs::create_dir_all(dest.parent().unwrap()).map_err(|_| "comments.SaveStatus")?;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(dest)
        .map_err(|e| {
            if e.kind() == ErrorKind::AlreadyExists {
                "comments.Unchecked"
            } else {
                "comments.SaveStatus"
            }
        })?;
    file.try_lock().map_err(|_| "comments.LockStatus")?;
    Ok(file)
}

pub(crate) fn finish(root: &Path, thread: &Thread) -> Result<(), String> {
    let dest = path(root, thread)?.with_extension("sending");
    let file = match std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&dest)
    {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err("comments.ReadStatus".into()),
    };
    file.try_lock().map_err(|_| "comments.StillSending")?;
    drop(file);
    std::fs::remove_file(dest).map_err(|_| "comments.ClearStatus".into())
}

pub(crate) fn read(root: &Path, thread: &Thread) -> Result<String, String> {
    match std::fs::read_to_string(path(root, thread)?) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(_) => Err("comments.ReadDraft".into()),
    }
}

pub(crate) fn write(root: &Path, thread: &Thread, text: &str) -> Result<(), String> {
    let dest = path(root, thread)?;
    if text.is_empty() {
        return match std::fs::remove_file(dest) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(_) => Err("comments.ClearDraft".into()),
        };
    }
    let dir = dest.parent().unwrap();
    let store = || -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(text.as_bytes())?;
        file.persist(&dest)?;
        Ok(())
    };
    store().map_err(|_| "comments.SaveDraft".into())
}

#[test]
fn roots_work_types_and_reply_threads_do_not_share_drafts() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let mut t = Thread {
        work: crate::routes::LinkTarget {
            kind: "artwork".into(),
            id: "71".into(),
        },
        parent: None,
    };
    write(a.path(), &t, "一").unwrap();
    t.parent = Some("8".into());
    write(a.path(), &t, "二").unwrap();
    t.work.kind = "novel".into();
    assert_eq!(read(a.path(), &t).unwrap(), "");
    write(a.path(), &t, "三").unwrap();
    assert_eq!(read(b.path(), &t).unwrap(), "");
    write(a.path(), &t, "").unwrap();
    assert_eq!(read(a.path(), &t).unwrap(), "");
    t.work.kind = "artwork".into();
    assert_eq!(read(a.path(), &t).unwrap(), "二");
    t.parent = None;
    assert_eq!(read(a.path(), &t).unwrap(), "一");
}

#[test]
fn uncertain_submissions_survive_reopening_and_inflight_ones_cannot_be_retried() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let t = Thread {
        work: crate::routes::LinkTarget {
            kind: "novel".into(),
            id: "13".into(),
        },
        parent: Some("8".into()),
    };
    let guard = begin(root, &t).unwrap();
    assert!(pending(root, &t).unwrap());
    assert!(begin(root, &t).is_err());
    assert!(finish(root, &t).is_err());
    drop(guard);
    assert!(pending(root, &t).unwrap());
    assert!(begin(root, &t).is_err());
    finish(root, &t).unwrap();
    assert!(!pending(root, &t).unwrap());
    drop(begin(root, &t).unwrap());
}
