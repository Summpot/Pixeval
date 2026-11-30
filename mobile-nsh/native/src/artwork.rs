use crate::{
    DECODERS, Session,
    archive::{image_ratio, read_image_bytes},
    display_page, load_page_image, runtime,
    shelf::private_outputs,
};
use nsh_core::prelude::*;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::BufReader;
use std::path::{Component, Path};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

const EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp"];
const MIXED_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "cbz", "zip", "epub"];

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct ArtCard {
    pub kind: String,
    pub id: String,
    pub file: String,
    pub title: String,
    pub author: String,
    pub ratio: f64,
}

#[derive(Clone, Default)]
struct Scan(Arc<AtomicU64>);

/// Lists finished individual images in the private download library.
#[module]
pub struct DownloadedArt;

#[module]
impl DownloadedArt {
    /// Reads image headers for the waterfall without decoding its full-size works.
    pub async fn list(mixed: Option<bool>) -> Result<Vec<ArtCard>, String> {
        let scan = global::<Scan>().get_untracked().0;
        let generation = scan.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        let session = runtime().await?;
        blocking(move || {
            let root = session.directories().downloads;
            let cancelled = || scan.load(Ordering::Relaxed) != generation;
            let mixed = mixed.unwrap_or(false);
            let extensions = if mixed { MIXED_EXTENSIONS } else { EXTENSIONS };
            let files = private_outputs(&session, extensions, mixed, cancelled)?;
            let mut cards = Vec::with_capacity(files.len());
            let mut header = Vec::new();
            for (item, path) in files {
                if cancelled() {
                    return Err("已取消读取".into());
                }
                let Some(file) = path.strip_prefix(&root).ok().and_then(Path::to_str) else {
                    continue;
                };
                let ext = path
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default();
                let zipped_animation = ext.eq_ignore_ascii_case("zip")
                    && session.downloads().is_ugoira_zip(&item.key);
                let (kind, ratio) = if path.is_dir() || zipped_animation {
                    ("animation", 1.0)
                } else if ext.eq_ignore_ascii_case("epub") {
                    ("novel", 1.25)
                } else if ext.eq_ignore_ascii_case("cbz") || ext.eq_ignore_ascii_case("zip") {
                    ("comic", 1.25)
                } else {
                    let Ok(input) = File::open(&path) else {
                        continue;
                    };
                    (
                        "image",
                        image_ratio(BufReader::new(input), &mut header).unwrap_or(1.0),
                    )
                };
                cards.push(ArtCard {
                    kind: kind.into(),
                    id: hex::encode(Sha256::digest(path.as_os_str().as_encoded_bytes())),
                    file: file.into(),
                    title: item.title,
                    author: item.author,
                    ratio,
                });
            }
            Ok(cards)
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Opens a completed, private Original-format animation from the mixed gallery.
    pub async fn open_animation(
        id: String,
    ) -> Result<Option<crate::ugoira::AnimationInfo>, String> {
        let scan = global::<Scan>().get_untracked().0;
        let generation = scan.load(Ordering::Relaxed);
        let session = runtime().await?;
        let downloads = std::path::PathBuf::from(session.directories().downloads);
        let (title, path) = blocking(move || {
            private_outputs(&session, &[], true, || false)?
                .into_iter()
                .find(|(_, path)| {
                    hex::encode(Sha256::digest(path.as_os_str().as_encoded_bytes())) == id
                })
                .map(|(item, path)| (item.title, path))
                .ok_or_else(|| "动图目录已移除或移动，请刷新作品流".to_string())
        })
        .await
        .map_err(|e| e.to_string())??;
        crate::ugoira::open_download(path, downloads, title, move || {
            scan.load(Ordering::Relaxed) == generation
        })
        .await
    }

    /// Stops a gallery scan when the page leaves the stack.
    pub fn cancel(_cx: &mut ModuleCx) {
        cancel_scan();
    }

    /// Resolves the current profile's original, staging account files in shareable storage.
    pub async fn share_file(file: String) -> Result<String, String> {
        let session = runtime().await?;
        let shared = crate::accounts::share_root()?;
        let guest = crate::accounts::is_guest();
        blocking(move || {
            let downloads = session.directories().downloads;
            let path = image_path(
                Path::new(&downloads),
                Path::new(&file),
                "作品文件已移除或移动",
            )?;
            if guest {
                return nsh_core::access::canonicalize(&path)
                    .map(|p| p.to_string_lossy().into_owned())
                    .map_err(|e| e.to_string());
            }
            let input = File::open(&path).map_err(|e| e.to_string())?;
            let size = input.metadata().map_err(|e| e.to_string())?.len();
            let bytes = read_image_bytes(input, size)?;
            if !matches!(
                image::guess_format(&bytes),
                Ok(image::ImageFormat::Jpeg | image::ImageFormat::Png | image::ImageFormat::WebP)
            ) {
                return Err("无法识别作品的图像格式".into());
            }
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or("无效的作品文件名")?;
            crate::shared_page::publish(&shared, &hex::encode(Sha256::digest(&bytes)), name, &bytes)
        })
        .await
        .map_err(|e| e.to_string())?
    }
}

pub(super) fn cancel_scan() {
    global::<Scan>()
        .get_untracked()
        .0
        .fetch_add(1, Ordering::Relaxed);
}

pub(super) fn image_path(root: &Path, relative: &Path, missing: &str) -> Result<std::path::PathBuf, String> {
    if !relative
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
        || !relative
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| EXTENSIONS.iter().any(|ext| ext.eq_ignore_ascii_case(e)))
    {
        return Err("无效的作品路径".into());
    }
    let path = root.join(relative).canonicalize().map_err(|_| missing)?;
    if !path.starts_with(root) || !path.is_file() {
        return Err(missing.into());
    }
    Ok(path)
}

#[derive(Clone, Debug, PartialEq, Props)]
pub struct ArtworkImageProps {
    /// Relative file returned for a card by DownloadedArt.list.
    pub file: Prop<String>,
    /// Use a disk-cached, gallery-sized preview.
    #[prop(default = false)]
    pub thumbnail: Prop<bool>,
    /// Render a long image at the available width in layout points.
    #[prop(default = 0)]
    pub reading_width: Prop<u32>,
}

/// Displays a private downloaded image without transferring its pixels through JS.
#[component]
pub fn ArtworkImage(props: ArtworkImageProps) -> impl IntoElement {
    let result = resource(
        move || {
            Some((
                global::<Session>().get()?,
                props.file.get(),
                props.thumbnail.get(),
                props.reading_width.get(),
            ))
        },
        |(session, relative, thumbnail, width), _| async move {
            let permit = DECODERS.acquire().await.map_err(|e| e.to_string())?;
            blocking(move || {
                let _permit = permit;
                let root = session.directories().downloads;
                let root = Path::new(&root);
                let relative = Path::new(&relative);
                let missing = "作品文件已移除或移动，请刷新作品流";
                let path = image_path(root, relative, missing)?;
                let file = File::open(&path).map_err(|_| missing)?;
                let meta = file.metadata().map_err(|e| e.to_string())?;
                let original = || read_image_bytes(file, meta.len());
                let cache = session.cache();
                // A replaced download at the same destination needs a new preview.
                // If the filesystem has no timestamp, key it by the actual contents.
                if let Some(stamp) = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                {
                    let id = hex::encode(Sha256::digest(path.as_os_str().as_encoded_bytes()));
                    let key = format!("art:{id}:{}:{}", meta.len(), stamp.as_nanos());
                    load_page_image(&cache, &key, thumbnail, width, original)
                } else {
                    let bytes = original()?;
                    let key = format!("art:{}", hex::encode(Sha256::digest(&bytes)));
                    load_page_image(&cache, &key, thumbnail, width, || Ok(bytes))
                }
            })
            .await
            .map_err(|e| e.to_string())?
        },
    );
    display_page(result, props.reading_width, || None, move || {
        let kind = if props.thumbnail.get() {
            "preview"
        } else {
            "art"
        };
        format!("{kind}-{}", props.file.get())
    })
}
