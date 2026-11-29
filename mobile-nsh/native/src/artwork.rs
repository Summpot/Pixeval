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

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct ArtCard {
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
    pub async fn list() -> Result<Vec<ArtCard>, String> {
        let scan = global::<Scan>().get_untracked().0;
        let generation = scan.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        let session = runtime().await?;
        blocking(move || {
            let root = session.directories().downloads;
            let cancelled = || scan.load(Ordering::Relaxed) != generation;
            let files = private_outputs(&session, EXTENSIONS, cancelled)?;
            let mut cards = Vec::with_capacity(files.len());
            let mut header = Vec::new();
            for (item, path) in files {
                if cancelled() {
                    return Err("已取消读取".into());
                }
                let Some(file) = path.strip_prefix(&root).ok().and_then(Path::to_str) else {
                    continue;
                };
                let Ok(input) = File::open(&path) else {
                    continue;
                };
                let ratio = image_ratio(BufReader::new(input), &mut header).unwrap_or(1.0);
                cards.push(ArtCard {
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

    /// Stops a gallery scan when the page leaves the stack.
    pub fn cancel(_cx: &mut ModuleCx) {
        global::<Scan>()
            .get_untracked()
            .0
            .fetch_add(1, Ordering::Relaxed);
    }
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
                if !relative
                    .components()
                    .all(|part| matches!(part, Component::Normal(_)))
                {
                    return Err("无效的作品路径".into());
                }
                let missing = "作品文件已移除或移动，请刷新作品流";
                let path = root.join(relative).canonicalize().map_err(|_| missing)?;
                if !path.starts_with(root) || !path.is_file() {
                    return Err(missing.into());
                }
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
    display_page(result, props.reading_width, move || {
        let kind = if props.thumbnail.get() {
            "preview"
        } else {
            "art"
        };
        format!("{kind}-{}", props.file.get())
    })
}
