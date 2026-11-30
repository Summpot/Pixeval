use crate::archive::read_image_bytes;
use crate::ugoira::Frame;
use pixeval_cache::ImageCache;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub const INTERVALS: &str = "intervals in milliseconds.csv";

/// Opens the frame directory produced by the download manager's Original format.
pub struct FrameDirectory {
    path: PathBuf,
    cache_id: String,
}

impl FrameDirectory {
    pub fn open(path: &Path, downloads: &Path) -> Result<(Self, Vec<Frame>), String> {
        let path = path.canonicalize().map_err(|e| e.to_string())?;
        if !path.starts_with(downloads) || path == downloads {
            return Err("动图目录不在私有下载目录内".into());
        }
        let csv = Self::file(&path, INTERVALS)?;
        let mut text = String::new();
        csv.take(super::ugoira::MAX_METADATA_BYTES + 1)
            .read_to_string(&mut text)
            .map_err(|e| e.to_string())?;
        if text.len() as u64 > super::ugoira::MAX_METADATA_BYTES {
            return Err("动图时长表超过 1 MiB".into());
        }
        let mut frames = text
            .trim()
            .split(',')
            .map(|field| {
                let delay = field
                    .trim()
                    .parse::<u32>()
                    .ok()
                    .filter(|&v| v > 0)
                    .ok_or("动图时长表包含无效帧间隔")?;
                Ok::<_, String>(Frame {
                    file: String::new(),
                    delay,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;

        for entry in fs::read_dir(&path).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            let name_path = Path::new(name);
            let Some(stem) = name_path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let Ok(index) = stem.parse::<usize>() else {
                continue;
            };
            if stem != index.to_string()
                || name_path.extension().is_some_and(|ext| {
                    !["jpeg", "jpg", "png", "webp"]
                        .iter()
                        .any(|s| ext.eq_ignore_ascii_case(s))
                })
            {
                continue;
            }
            let Some(frame) = frames.get_mut(index) else {
                continue;
            };
            if !entry.file_type().map_err(|e| e.to_string())?.is_file() {
                continue;
            }
            if !frame.file.is_empty() {
                return Err(format!("动图第 {} 帧文件重复", index + 1));
            }
            frame.file = name.to_owned();
        }
        if let Some(index) = frames.iter().position(|f| f.file.is_empty()) {
            return Err(format!("动图缺少第 {} 帧", index + 1));
        }
        let cache_id = hex::encode(Sha256::digest(path.as_os_str().as_encoded_bytes()));
        Ok((Self { path, cache_id }, frames))
    }

    fn file(root: &Path, name: &str) -> Result<File, String> {
        let path = root.join(name).canonicalize().map_err(|e| e.to_string())?;
        if path.parent() != Some(root) || !path.is_file() {
            return Err("动图文件已移除或移动".into());
        }
        File::open(path).map_err(|e| e.to_string())
    }

    pub fn read(&self, name: &str, cache: &ImageCache) -> Result<Vec<u8>, String> {
        let file = Self::file(&self.path, name)?;
        let meta = file.metadata().map_err(|e| e.to_string())?;
        let Some(stamp) = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        else {
            return read_image_bytes(file, meta.len());
        };
        let key = format!(
            "ugoira-file:{}:{name}:{}:{}",
            self.cache_id,
            meta.len(),
            stamp.as_nanos()
        );
        if let Some(bytes) = cache.get(key.clone()) {
            return Ok(bytes);
        }
        let bytes = read_image_bytes(file, meta.len())?;
        cache.put(key, bytes.clone()).map_err(|e| e.to_string())?;
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_numbered_frames_against_the_downloaded_intervals() {
        let private = tempfile::tempdir().unwrap();
        let downloads = private.path().canonicalize().unwrap();
        let work = downloads.join("animation");
        fs::create_dir(&work).unwrap();
        fs::write(work.join(INTERVALS), "620,30").unwrap();
        fs::write(work.join("1.png"), []).unwrap();
        assert!(FrameDirectory::open(&work, &downloads).is_err());
        fs::write(work.join("0.jpg"), []).unwrap();
        let (_, frames) = FrameDirectory::open(&work, &downloads).unwrap();
        assert_eq!((&*frames[0].file, frames[0].delay), ("0.jpg", 620));
        assert_eq!((&*frames[1].file, frames[1].delay), ("1.png", 30));
        fs::write(work.join("1.jpg"), []).unwrap();
        assert!(FrameDirectory::open(&work, &downloads).is_err());
        fs::write(work.join(INTERVALS), "620,0").unwrap();
        assert!(FrameDirectory::open(&work, &downloads).is_err());
        let other = tempfile::tempdir().unwrap();
        assert!(FrameDirectory::open(&work, &other.path().canonicalize().unwrap()).is_err());
    }
}
