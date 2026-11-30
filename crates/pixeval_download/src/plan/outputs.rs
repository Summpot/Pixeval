use super::{AfterDownload, book::WorkItem};
use crate::{DownloadManager, DownloadState, engine::key::DownloadTaskKey};
use std::path::{Path, PathBuf};

// Use the task's explicit paths, never enumerate the destination directory:
// two works (or a user-created file) may occupy the same macro folder.
fn planned(work: &WorkItem) -> Vec<&str> {
    let children = || {
        work.children
            .iter()
            .map(|c| c.destination.as_str())
            .collect::<Vec<_>>()
    };
    let mut paths: Vec<&str> = match &work.blueprint.after {
        AfterDownload::None | AfterDownload::EncodeEach { .. } => children(),
        AfterDownload::WriteDelayCsv { path } => {
            let mut files = children();
            files.push(path);
            files
        }
        AfterDownload::PackManga { archive_path, .. } => vec![archive_path],
        AfterDownload::SaveUgoiraZip {
            archive, metadata, ..
        } => vec![archive, metadata],
        AfterDownload::SynthesizeUgoira { destination, .. }
        | AfterDownload::EncodeUgoira { destination, .. } => vec![destination],
        AfterDownload::WriteNovel(novel) => {
            let mut paths = if novel.delete_images_after {
                Vec::new()
            } else {
                children()
            };
            paths.insert(0, novel.novel_file.as_str());
            paths
        }
    };
    if paths.is_empty() && !work.blueprint.open_destination.is_empty() {
        paths.push(&work.blueprint.open_destination);
    }
    paths
}

fn existing(root: &Path, path: &str) -> Option<PathBuf> {
    let path = Path::new(path);
    if !path.symlink_metadata().ok()?.file_type().is_file() {
        return None;
    }
    let path = path.canonicalize().ok()?;
    path.strip_prefix(root).ok()?;
    Some(path)
}

// A legacy record can point outside the active library. A reset may remove
// both published output and staging files before it starts a replacement.
pub(super) fn reset_allowed(
    book: &super::book::WorkBook,
    key: &DownloadTaskKey,
    root: &Path,
) -> bool {
    let Some(work) = book.works.get(key) else {
        return false;
    };
    let Ok(root) = root.canonicalize() else {
        return false;
    };
    let mut occupied = std::collections::HashSet::new();
    let paths = |w: &WorkItem| {
        let mut result = planned(w)
            .into_iter()
            .map(PathBuf::from)
            .collect::<Vec<_>>();
        result.extend(w.children.iter().map(|c| PathBuf::from(&c.destination)));
        result
    };
    let destination = Path::new(&work.blueprint.destination);
    let within = |p: &Path| {
        p.is_absolute()
            && !p.components().any(|c| c == std::path::Component::ParentDir)
            && p.ancestors()
                .find(|a| a.symlink_metadata().is_ok())
                .and_then(|a| a.canonicalize().ok())
                .is_some_and(|p| p.starts_with(&root))
    };
    if !within(destination) {
        return false;
    }
    for path in paths(work) {
        if !within(&path) {
            return false;
        }
        if let Ok(meta) = path.symlink_metadata() {
            if !meta.file_type().is_file() {
                return false;
            }
            let Ok(canonical) = path.canonicalize() else {
                return false;
            };
            occupied.insert(canonical);
        }
    }
    occupied.is_empty()
        || !book.works.iter().any(|(other, work)| {
            other != key
                && paths(work)
                    .into_iter()
                    .any(|p| p.canonicalize().is_ok_and(|p| occupied.contains(&p)))
        })
}
impl DownloadManager {
    /// Completed runs in queue order, including subscriptions outside the current UI folder list.
    /// The generation distinguishes a reset that finished between two observer notifications.
    pub fn completed_generations(&self) -> Vec<(DownloadTaskKey, u64)> {
        let book = self.book.read();
        book.order.iter().filter_map(|key| {
            let work = book.works.get(key)?;
            (work.presentation().0 == DownloadState::Completed).then(|| (key.clone(), work.generation))
        }).collect()
    }

    /// Returns existing finished files owned by this task inside this library.
    pub fn completed_output_files(
        &self,
        key: &DownloadTaskKey,
        root: &Path,
    ) -> Result<Vec<PathBuf>, String> {
        let root = root.canonicalize().map_err(|_| "下载目录不可用")?;
        let book = self.book.read();
        let work = book.works.get(key).ok_or("下载记录已移除")?;
        if work.presentation().0 != DownloadState::Completed {
            return Err("任务尚未完成".into());
        }
        let mut files = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for path in planned(work).into_iter().filter_map(|s| existing(&root, s)) {
            if seen.insert(path.clone()) {
                files.push(path);
            }
        }
        Ok(files)
    }

    /// Removes just the explicitly chosen output, retaining the task and any
    /// sibling files. Other tasks referencing the same output retain ownership.
    pub fn delete_completed_output(
        &self,
        key: &DownloadTaskKey,
        root: &Path,
        chosen: &Path,
    ) -> Result<(), String> {
        let root = root.canonicalize().map_err(|_| "下载目录不可用")?;
        let book = self.book.write();
        let work = book.works.get(key).ok_or("下载记录已移除")?;
        if work.presentation().0 != DownloadState::Completed {
            return Err("任务尚未完成".into());
        }
        let chosen = chosen.canonicalize().map_err(|_| "所选文件已移动或移除")?;
        if !planned(work)
            .into_iter()
            .any(|s| existing(&root, s).as_deref() == Some(&chosen))
        {
            return Err("文件不属于本资料内的任务".into());
        }
        if book.works.iter().any(|(other, item)| {
            other != key
                && planned(item)
                    .into_iter()
                    .any(|s| existing(&root, s).as_deref() == Some(&chosen))
        }) {
            return Err("另一下载任务仍使用此文件".into());
        }
        std::fs::remove_file(chosen).map_err(|_| "无法删除所选文件，请检查文件占用或权限".into())
    }
}
