use crate::{
    OpenBook,
    archive::Comic,
    epub::Epub,
    novel::{self, NovelInfo},
    runtime,
};
use nsh_core::prelude::*;
use pixeval_download::DownloadState;
use pixeval_download::plan::DownloadItemSnapshot;
use pixeval_native::app::mobile::MobileRuntime;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Seek};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use zip::ZipArchive;

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct ShelfItem {
    pub id: String,
    pub title: String,
    pub author: String,
    pub novel: bool,
}

pub(super) fn private_outputs(
    runtime: &MobileRuntime,
    extensions: &[&str],
    include_frame_folders: bool,
    cancelled: impl Fn() -> bool,
) -> Result<Vec<(DownloadItemSnapshot, PathBuf)>, String> {
    let root = PathBuf::from(runtime.directories().downloads)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let snapshot = runtime.download_snapshot_with_subscriptions()?;
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    for item in snapshot
        .ordinary_items
        .into_iter()
        .chain(snapshot.folders.into_iter().flat_map(|folder| folder.items))
    {
        if cancelled() {
            return Err("已取消读取".into());
        }
        if item.state != DownloadState::Completed {
            continue;
        }
        let path = PathBuf::from(&item.open_destination);
        let accepted_file = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                extensions
                    .iter()
                    .any(|allowed| ext.eq_ignore_ascii_case(allowed))
            });
        let zipped_animation = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
            && runtime.downloads().is_ugoira_zip(&item.key);
        if zipped_animation && crate::ugoira::zip_metadata(&path).is_none() {
            continue;
        }
        if (!accepted_file && !(include_frame_folders && (path.is_dir() || zipped_animation)))
            || (zipped_animation && !include_frame_folders)
        {
            continue;
        }
        let Ok(path) = path.canonicalize() else {
            continue;
        };
        if !path.starts_with(&root) || path == root {
            continue;
        }
        let is_file = accepted_file && path.is_file();
        let is_animation = include_frame_folders
            && (zipped_animation
                || (path.is_dir() && path.join(crate::ugoira_folder::INTERVALS).is_file()));
        if !(is_file || is_animation) || !seen.insert(path.clone()) {
            continue;
        }
        entries.push((item, path));
    }
    Ok(entries)
}

fn completed(runtime: &MobileRuntime) -> Result<Vec<(ShelfItem, PathBuf)>, String> {
    Ok(
        private_outputs(runtime, &["zip", "cbz", "epub"], false, || false)?
            .into_iter()
            .map(|(item, path)| {
                let novel = std::path::Path::new(&item.open_destination)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("epub"));
                let id = hex::encode(Sha256::digest(path.as_os_str().as_encoded_bytes()));
                (
                    ShelfItem {
                        id,
                        title: item.title,
                        author: item.author,
                        novel,
                    },
                    path,
                )
            })
            .collect(),
    )
}

enum Opened {
    Comic(Comic, String),
    Novel(Epub),
}

fn read_book(
    item: ShelfItem,
    path: PathBuf,
    cancelled: impl Fn() -> bool,
) -> Result<Opened, String> {
    if item.novel {
        let (file, digest) = read_file(&path, cancelled)?;
        Epub::from_file(file, digest, item.title).map(Opened::Novel)
    } else {
        let (archive, digest) = read_archive(&path, cancelled)?;
        Ok(Opened::Comic(
            Comic::from_archive(archive, digest)?,
            item.title,
        ))
    }
}

pub(super) fn read_archive(
    path: &std::path::Path,
    cancelled: impl Fn() -> bool,
) -> Result<(ZipArchive<File>, String), String> {
    let (file, digest) = read_file(path, cancelled)?;
    let archive = ZipArchive::new(file).map_err(|_| "无法读取书籍归档")?;
    Ok((archive, digest))
}

fn read_file(path: &std::path::Path, cancelled: impl Fn() -> bool) -> Result<(File, String), String> {
    let mut file = File::open(path).map_err(|e| format!("无法打开成品：{e}"))?;
    // Private downloads already have a file handle. Stream the content key
    // without imposing the system picker's in-memory import limit.
    let mut hash = Sha256::new();
    let mut buffer = [0; 32 * 1024];
    loop {
        if cancelled() {
            return Err("已取消读取".into());
        }
        let n = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    file.rewind().map_err(|e| e.to_string())?;
    let digest = hex::encode(hash.finalize());
    Ok((file, digest))
}

#[derive(Clone, Default)]
struct Selection(Arc<AtomicU64>);

/// Reads book files completed by the local download manager.
#[module]
pub struct Bookshelf;

#[module]
impl Bookshelf {
    /// Returns finished CBZ and EPUB files still present in private downloads.
    pub async fn list() -> Result<Vec<ShelfItem>, String> {
        let session = runtime().await?;
        blocking(move || {
            completed(&session).map(|entries| entries.into_iter().map(|(item, _)| item).collect())
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Rechecks the task and opens its current output without invoking a picker.
    pub async fn open(id: String) -> Result<Option<NovelInfo>, String> {
        let selection = global::<Selection>().get_untracked().0;
        let epoch = selection.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        let worker = selection.clone();
        let session = runtime().await?;
        let book = blocking(move || {
            let (item, path) = completed(&session)?
                .into_iter()
                .find(|(item, _)| item.id == id)
                .ok_or("成品已移除或移动，请刷新书目")?;
            read_book(item, path, || worker.load(Ordering::Relaxed) != epoch)
        })
        .await
        .map_err(|e| e.to_string())?;
        if selection.load(Ordering::Relaxed) != epoch {
            return Ok(None);
        }
        Ok(Some(match book? {
            Opened::Novel(book) => novel::select(book),
            Opened::Comic(book, title) => {
                let pages = book.page_count();
                global::<OpenBook>().set(Some(Arc::new(crate::ReaderBook::Archive(book))));
                NovelInfo {
                    identity: String::new(),
                    sync_marker: false,
                    lookup_marker: false,
                    series: None,
                    title,
                    chapter_titles: Vec::new(),
                    pages,
                    start: 0,
                }
            }
        }))
    }

    /// Discards an in-flight open when its bookshelf has left the stack.
    pub fn cancel(_cx: &mut ModuleCx) {
        cancel_selection();
    }
}

pub(super) fn cancel_selection() {
    global::<Selection>()
        .get_untracked()
        .0
        .fetch_add(1, Ordering::Relaxed);
}
