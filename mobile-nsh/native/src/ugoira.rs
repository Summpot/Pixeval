use crate::archive::{MAX_ARCHIVE_BYTES, decode_image, open_archive, read_image};
use crate::{DECODERS, runtime, ugoira_folder::FrameDirectory};
use nsh_core::element::ImageSrc;
use nsh_core::file_dialog::FileFilter;
use nsh_core::picker::{FilePickRequest, PickedStatus};
use nsh_core::prelude::*;
use pixeval_cache::ImageCache;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use zip::ZipArchive;

pub(super) const MAX_METADATA_BYTES: u64 = 1024 * 1024;
const MAX_FRAME_PIXELS: u64 = 4_000_000;
const REPLAY_BYTES: usize = 8 * 1024 * 1024;

// A small loop can keep its decoded native sources between turns. Larger
// loops stream the displayed frame and one successor. The playback task
// owns this buffer, so pausing, seeking and leaving all release it.
struct ReplayFrames {
    frames: Vec<Option<ImageSrc>>,
    remaining: usize,
}

impl ReplayFrames {
    fn new(count: usize) -> Self {
        Self {
            frames: if count <= 32 {
                vec![None; count]
            } else {
                Vec::new()
            },
            remaining: REPLAY_BYTES,
        }
    }

    fn remember(&mut self, index: usize, image: &ImageSrc, bytes: usize) {
        if let Some(slot) = self.frames.get_mut(index) {
            if bytes <= self.remaining {
                *slot = Some(image.clone());
                self.remaining -= bytes;
            } else {
                self.frames.clear();
            }
        }
    }
}

// Key reusable frames by content while keeping large, uncompressed frames on the streaming path.
fn frame_source(
    rgba: image::RgbaImage,
    encoded: &[u8],
    budget: usize,
) -> Result<(ImageSrc, usize), String> {
    let size = rgba.as_raw().len();
    let (width, height) = rgba.dimensions();
    // Preserve a validated static PNG when its inline source is smaller than the RGBA buffer.
    // An APNG must still display only its selected frame on Pixiv's metadata clock.
    let encoded_size = "data:image/png;base64,".len() + encoded.len().div_ceil(3) * 4;
    if encoded_size <= size
        && encoded.starts_with(b"\x89PNG\r\n\x1a\n")
        && image::codecs::png::PngDecoder::new(std::io::Cursor::new(encoded))
            .and_then(|decoder| decoder.is_apng())
            .is_ok_and(|animated| !animated)
    {
        return Ok((crate::png_source(encoded), size));
    }
    if size <= budget {
        let png = crate::raster_png(width, height, &rgba)?;
        let uri_bytes = "data:image/png;base64,".len() + png.len().div_ceil(3) * 4;
        if uri_bytes <= budget {
            return Ok((crate::png_source(&png), size.max(uri_bytes)));
        }
    }
    Ok((ImageSrc::rgba(width, height, rgba.into_raw()), size))
}

#[derive(Deserialize)]
pub(super) struct Frame {
    pub file: String,
    pub delay: u32,
}

#[derive(Deserialize)]
struct Metadata {
    frames: Vec<Frame>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum MetadataFile {
    Response { ugoira_metadata: Metadata },
    Metadata(Metadata),
}

pub(super) struct Animation {
    frames: Vec<Frame>,
    total_ms: u32,
    source: FrameSource,
}

enum FrameSource {
    Archive {
        zip: Mutex<ZipArchive<File>>,
        digest: String,
    },
    Directory(FrameDirectory),
}

impl Metadata {
    fn parse(bytes: &[u8]) -> Result<Self, String> {
        let file = serde_json::from_slice(bytes).map_err(|_| "无法读取动图帧元数据")?;
        let (MetadataFile::Response {
            ugoira_metadata: metadata,
        }
        | MetadataFile::Metadata(metadata)) = file;
        if metadata.frames.is_empty() {
            return Err("元数据中没有动图帧".into());
        }
        Ok(metadata)
    }
}

impl Animation {
    fn open(metadata: Metadata, zip: &[u8], directory: &Path) -> Result<Self, String> {
        let archive = open_archive(zip, directory)?;
        Self::from_archive(metadata, archive, hex::encode(Sha256::digest(zip)))
    }

    fn from_archive(
        metadata: Metadata,
        archive: ZipArchive<File>,
        digest: String,
    ) -> Result<Self, String> {
        for frame in &metadata.frames {
            if archive.index_for_name(&frame.file).is_none() {
                return Err(format!("动图缺少帧：{}", frame.file));
            }
            if frame.file.ends_with('/') {
                return Err(format!("无效的动图帧：{}", frame.file));
            }
        }
        Self::new(
            metadata.frames,
            FrameSource::Archive {
                zip: Mutex::new(archive),
                digest,
            },
        )
    }

    fn new(frames: Vec<Frame>, source: FrameSource) -> Result<Self, String> {
        let total_ms = frames.iter().try_fold(0u32, |sum, frame| {
            if frame.delay == 0 {
                return Err(format!("无效的动图帧：{}", frame.file));
            }
            sum.checked_add(frame.delay)
                .ok_or_else(|| "动图时长超出限制".to_string())
        })?;
        Ok(Self {
            frames,
            total_ms,
            source,
        })
    }

    fn read_frame<T>(
        &self,
        index: usize,
        cache: &ImageCache,
        render: impl FnOnce(&[u8]) -> Result<T, String>,
    ) -> Result<T, String> {
        let name = &self.frames[index].file;
        let (zip, key) = match &self.source {
            FrameSource::Directory(folder) => {
                let bytes = folder.read(name, cache)?;
                return render(&bytes);
            }
            FrameSource::Archive { zip, digest } => (zip, format!("ugoira:{digest}:{name}")),
        };
        if let Some(bytes) = cache.get(key.clone()) {
            return render(&bytes);
        }
        let bytes = {
            let mut archive = zip.lock().map_err(|_| "动图读取已中断")?;
            let entry = archive.by_name(name).map_err(|e| e.to_string())?;
            read_image(entry)?
        };
        let frame = render(&bytes)?;
        let _ = cache.put(key, bytes);
        Ok(frame)
    }

    async fn decode(
        self: &Arc<Self>,
        index: usize,
        cache: Arc<ImageCache>,
        replay: &mut ReplayFrames,
    ) -> Result<ImageSrc, String> {
        if let Some(Some(image)) = replay.frames.get(index) {
            return Ok(image.clone());
        }
        let permit = DECODERS.acquire().await.map_err(|e| e.to_string())?;
        let animation = self.clone();
        let budget = if replay.frames.is_empty() {
            0
        } else {
            replay.remaining
        };
        let (image, size) = blocking(move || {
            let _permit = permit;
            animation
                .read_frame(index, &cache, |bytes| {
                    frame_source(
                        decode_image(bytes, MAX_FRAME_PIXELS)?.into_rgba8(),
                        bytes,
                        budget,
                    )
                })
                .map_err(|error| format!("第 {} 帧：{error}", index + 1))
        })
        .await
        .map_err(|e| e.to_string())??;
        replay.remember(index, &image, size);
        Ok(image)
    }
}

type OpenAnimation = Option<Arc<Animation>>;

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct AnimationInfo {
    pub title: String,
    pub frames: u32,
    pub duration_ms: u32,
}

/// Opens an offline Pixiv Ugoira metadata response and its original ZIP.
#[module]
pub struct Ugoira;

#[module]
impl Ugoira {
    /// Picks the metadata and ZIP, returning null if either picker is cancelled.
    pub async fn open() -> Result<Option<AnimationInfo>, String> {
        let profile = crate::accounts::epoch();
        let request = FilePickRequest::default()
            .max_size(MAX_METADATA_BYTES)
            .filter(FileFilter::new("动图帧元数据", ["json"]));
        let Some(file) = pick_files(request).await.into_iter().next() else {
            return Ok(None);
        };
        if file.status != PickedStatus::Read {
            return Err("动图帧元数据超过 1 MiB".into());
        }
        let metadata = blocking(move || Metadata::parse(file.data.bytes()))
            .await
            .map_err(|e| e.to_string())??;
        let request = FilePickRequest::default()
            .max_size(MAX_ARCHIVE_BYTES)
            .filter(FileFilter::new("动图原始 ZIP", ["zip"]));
        let Some(file) = pick_files(request).await.into_iter().next() else {
            return Ok(None);
        };
        if file.status != PickedStatus::Read {
            return Err("动图文件超过 64 MiB".into());
        }
        let title = file.name;
        if crate::accounts::epoch() != profile {
            return Ok(None);
        }
        let runtime = runtime().await?;
        if crate::accounts::epoch() != profile {
            return Ok(None);
        }
        let animation = blocking(move || {
            Animation::open(
                metadata,
                file.data.bytes(),
                Path::new(&runtime.directories().cache),
            )
        })
        .await
        .map_err(|e| e.to_string())??;
        if crate::accounts::epoch() != profile {
            return Ok(None);
        }
        Ok(Some(select(animation, title)))
    }

    /// Releases the open ZIP when the player leaves the navigation stack.
    pub fn close(_cx: &mut ModuleCx) {
        release();
    }
}

pub(super) fn release() {
    global::<OpenAnimation>().set(None);
}

pub(super) fn select(animation: Animation, title: String) -> AnimationInfo {
    let info = AnimationInfo {
        title,
        frames: animation.frames.len() as u32,
        duration_ms: animation.total_ms,
    };
    global::<OpenAnimation>().set(Some(Arc::new(animation)));
    info
}

pub(super) fn zip_metadata(path: &Path) -> Option<std::path::PathBuf> {
    if !path.extension()?.eq_ignore_ascii_case("zip") || !path.is_file() {
        return None;
    }
    let mut name = path.as_os_str().to_owned();
    name.push(".ugoira.json");
    let sidecar = std::path::PathBuf::from(name);
    std::fs::symlink_metadata(&sidecar)
        .ok()?
        .is_file()
        .then_some(sidecar)
}

/// Uses the returned ZIP and named frame table from the same Pixiv metadata response.
pub(super) async fn fetch_online(
    metadata: pixeval_mako::UgoiraMetadata,
    cache: Arc<ImageCache>,
    directory: String,
) -> Result<Animation, String> {
    let url = metadata.zip_urls.medium;
    if !crate::discovery::preview_url(&url) || metadata.frames.is_empty() {
        return Err("Pixiv 未返回可播放的动图 ZIP 或帧时序".into());
    }
    let frames = metadata
        .frames
        .into_iter()
        .map(|frame| {
            if frame.file.is_empty() || frame.delay <= 0 {
                return Err("Pixiv 返回了无效的动图帧或延迟");
            }
            Ok(Frame {
                file: frame.file,
                delay: frame.delay as u32,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let bytes = cache
        .get_or_fetch_bounded(url, "https://www.pixiv.net/".into(), MAX_ARCHIVE_BYTES)
        .await
        .map_err(|error| match error {
            pixeval_cache::CacheError::ItemTooLarge { .. } => "动图文件超过 64 MiB",
            _ => "无法下载动图 ZIP，请检查网络后重试",
        })?;
    blocking(move || Animation::open(Metadata { frames }, &bytes, Path::new(&directory)))
        .await
        .map_err(|e| e.to_string())?
}

pub(super) async fn open_download(
    path: std::path::PathBuf,
    downloads: std::path::PathBuf,
    title: String,
    current: impl Fn() -> bool + Clone + Send + 'static,
) -> Result<Option<AnimationInfo>, String> {
    let still_open = current.clone();
    let animation = blocking(move || {
        if let Some(sidecar) = zip_metadata(&path) {
            use std::io::Read;
            if !path.starts_with(&downloads) {
                return Err("动图不在私有下载目录内".into());
            }
            let file = File::open(sidecar).map_err(|e| e.to_string())?;
            let mut bytes = Vec::new();
            file.take(MAX_METADATA_BYTES + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes.len() as u64 > MAX_METADATA_BYTES {
                return Err("动图帧元数据过大".into());
            }
            let metadata = Metadata::parse(&bytes)?;
            let (archive, digest) = crate::shelf::read_archive(&path, || !still_open())?;
            return Animation::from_archive(metadata, archive, digest);
        }
        let (folder, frames) = FrameDirectory::open(&path, &downloads)?;
        Animation::new(frames, FrameSource::Directory(folder))
    })
    .await
    .map_err(|e| e.to_string())?;
    if !current() {
        return Ok(None);
    }
    Ok(Some(select(animation?, title)))
}

#[derive(Debug, Clone, PartialEq, Props)]
pub struct UgoiraPlayerProps {
    /// Zero-based frame requested by the latest playback command.
    pub start: Prop<u32>,
    /// Advance and loop after displaying the requested frame.
    pub playing: Prop<bool>,
    /// A new command can restart the same frame in the same play state.
    pub revision: Prop<u32>,
}

#[derive(Debug, Clone, PartialEq, Event)]
pub enum UgoiraPlayerEvent {
    /// Zero-based index of the frame currently on screen.
    Frame(u32),
    /// Decoding stopped at an unreadable frame.
    Failure(String),
}

/// Keeps the displayed frame and decodes at most one frame ahead.
#[component]
pub fn UgoiraPlayer(props: UgoiraPlayerProps, cx: Scope<UgoiraPlayerEvent>) -> impl IntoElement {
    let sources = signal((ImageSrc::from(""), ImageSrc::from("")));
    // The mobile image loader clears a view while uploading a new bitmap.
    // Keep the previous frame visible during that handoff.
    let show = move |next| sources.set((sources.get_untracked().1, next));
    let displayed = stored(None::<usize>);
    effect(move || {
        if lifecycle() != nsh_core::platform::Lifecycle::Active {
            return;
        }
        let _revision = props.revision.get();
        let index = props.start.get() as usize;
        let playing = props.playing.get();
        let Some(animation) = global::<OpenAnimation>().get() else {
            return;
        };
        let Some(runtime) = global::<crate::Session>().get() else {
            return;
        };
        if index >= animation.frames.len() {
            return;
        }
        let cache = runtime.cache();
        spawn(async move {
            let mut index = index;
            let mut replay = ReplayFrames::new(animation.frames.len());
            if displayed.get() != Some(index) {
                match animation.decode(index, cache.clone(), &mut replay).await {
                    Ok(src) => show(src),
                    Err(e) => {
                        cx.emit(UgoiraPlayerEvent::Failure(e));
                        return;
                    }
                }
                displayed.replace(Some(index));
            }
            let mut deadline = nsh_core::time::now();
            loop {
                cx.emit(UgoiraPlayerEvent::Frame(index as u32));
                if !playing || animation.frames.len() == 1 {
                    return;
                }
                // Keep the metadata clock across display ticks. If decoding
                // falls behind by a whole frame, start the next one from now.
                deadline = (deadline + Duration::from_millis(animation.frames[index].delay.into()))
                    .max(nsh_core::time::now());
                index = (index + 1) % animation.frames.len();
                let next = animation.decode(index, cache.clone(), &mut replay).await;
                timer_until(deadline).await;
                match next {
                    Ok(src) => {
                        show(src);
                        displayed.replace(Some(index));
                    }
                    Err(e) => {
                        cx.emit(UgoiraPlayerEvent::Failure(e));
                        return;
                    }
                }
            }
        });
    });
    image(move || sources.get().1)
        .placeholder(move || sources.get().0)
        .fade_duration(0.0)
        .flex_1()
        .object_fit(ResizeMode::Contain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};
    use zip::write::SimpleFileOptions;

    #[test]
    fn online_metadata_uses_the_requested_zip_and_validates_named_frames() {
        use pixeval_mako::{UgoiraFrame, UgoiraMetadata, UgoiraZipUrls};
        let dir = tempfile::tempdir().unwrap();
        let directory = dir.path().display().to_string();
        let cache = ImageCache::new(directory.clone(), Some(32 << 20)).unwrap();
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for name in ["b.png", "unused.png", "a.png"] {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
        }
        let url = "https://i.pximg.net/zip/fixture.zip";
        cache
            .put(url.into(), zip.finish().unwrap().into_inner())
            .unwrap();
        let executor = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let open = |url: &str, names: &[(&str, i32)]| {
            let metadata = UgoiraMetadata {
                zip_urls: UgoiraZipUrls { medium: url.into() },
                frames: names
                    .iter()
                    .map(|(file, delay)| UgoiraFrame {
                        file: (*file).into(),
                        delay: *delay,
                    })
                    .collect(),
            };
            executor.block_on(fetch_online(metadata, cache.clone(), directory.clone()))
        };
        let anim = open(url, &[("a.png", 150), ("b.png", 850)]).unwrap();
        assert_eq!(anim.total_ms, 1000);
        assert_eq!(
            (&anim.frames[0].file, anim.frames[0].delay),
            (&"a.png".to_string(), 150)
        );
        assert!(open(url, &[("missing.png", 90)]).is_err());
        assert!(open(url, &[("b.png", -1)]).is_err());
        assert!(open("file:///unused", &[("a.png", 150)]).is_err());
    }

    #[test]
    fn replay_keeps_the_same_native_source_only_while_the_loop_fits() {
        let image = ImageSrc::rgba(1, 1, vec![10, 20, 30, 255]);
        let mut short = ReplayFrames::new(3);
        short.remember(0, &image, 4);
        assert_eq!(short.frames[0].as_ref(), Some(&image));
        short.remember(1, &image, REPLAY_BYTES - 4);
        short.remember(2, &image, 4);
        assert!(short.frames.is_empty());
        short.remember(0, &image, 4);
        assert!(short.frames.is_empty());
        assert!(ReplayFrames::new(5000).frames.is_empty());
    }

    #[test]
    fn reopening_a_small_loop_reuses_bitmap_keys_without_reusing_edited_pixels() {
        let frame = image::RgbaImage::from_pixel(144, 144, image::Rgba([20, 45, 120, 255]));
        let (source, cost) = frame_source(frame.clone(), &[], REPLAY_BYTES).unwrap();
        assert!(cost >= 144 * 144 * 4 && cost <= REPLAY_BYTES);
        assert_eq!(
            frame_source(frame.clone(), &[], REPLAY_BYTES).unwrap().0,
            source
        );
        let mut edited = frame.clone();
        edited.get_pixel_mut(0, 0).0[0] = 255;
        assert_ne!(frame_source(edited, &[], REPLAY_BYTES).unwrap().0, source);
        let png = crate::raster_png(frame.width(), frame.height(), &frame).unwrap();
        assert_eq!(
            frame_source(frame.clone(), &png, 0).unwrap().0,
            crate::png_source(&png)
        );
        assert_ne!(frame_source(frame, &[], 0).unwrap().0, source);
    }

    #[test]
    fn animated_png_entry_uses_only_the_selected_raster() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("frames.zip");
        let animated = dir.path().join("animated.png");
        let mut zip = zip::ZipWriter::new(File::create(&archive).unwrap());
        for (name, red) in [("a.png", 40), ("b.png", 160)] {
            let frame = image::RgbaImage::from_pixel(64, 64, image::Rgba([red, 20, 30, 255]));
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(&crate::raster_png(64, 64, &frame).unwrap())
                .unwrap();
        }
        drop(zip.finish().unwrap());
        pixeval_native::app::api::ugoira::export_ugoira(
            archive.to_str().unwrap().into(),
            animated.to_str().unwrap().into(),
            "apng".into(),
            vec![100, 250],
        )
        .unwrap();
        let encoded = std::fs::read(animated).unwrap();
        let rgba = decode_image(&encoded, MAX_FRAME_PIXELS)
            .unwrap()
            .into_rgba8();
        assert_eq!(rgba.get_pixel(0, 0).0, [40, 20, 30, 255]);
        let flattened = frame_source(rgba.clone(), &[], REPLAY_BYTES).unwrap().0;
        assert_ne!(flattened, crate::png_source(&encoded));
        assert_eq!(
            frame_source(rgba, &encoded, REPLAY_BYTES).unwrap().0,
            flattened
        );
    }

    #[test]
    fn reads_only_the_named_frames_with_their_own_delays() {
        let directory = tempfile::tempdir().unwrap();
        let cache =
            ImageCache::new(directory.path().display().to_string(), Some(32 << 20)).unwrap();
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, rgb) in [
            ("finish.png", [2, 8, 250]),
            ("unlisted.png", [0, 0, 0]),
            ("start.png", [240, 3, 0]),
        ] {
            let mut png = Cursor::new(Vec::new());
            image::RgbImage::from_pixel(8, 8, image::Rgb(rgb))
                .write_to(&mut png, image::ImageFormat::Png)
                .unwrap();
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(png.get_ref()).unwrap();
        }
        let bytes = zip.finish().unwrap().into_inner();
        let mut frames: Vec<_> = (0..5_000)
            .map(|_| Frame {
                file: "start.png".into(),
                delay: 40,
            })
            .collect();
        frames.push(Frame {
            file: "finish.png".into(),
            delay: 120,
        });
        let animation = Animation::open(Metadata { frames }, &bytes, directory.path()).unwrap();
        assert_eq!(animation.total_ms, 200_120);
        for (index, color) in [(0, [240, 3, 0, 255]), (5000, [2, 8, 250, 255])] {
            let pixels = animation
                .read_frame(index, &cache, |bytes| {
                    Ok(decode_image(bytes, MAX_FRAME_PIXELS)?.into_rgba8())
                })
                .unwrap();
            assert_eq!(pixels.get_pixel(0, 0).0, color);
        }
        assert!(
            cache
                .get(format!(
                    "ugoira:{}:unlisted.png",
                    hex::encode(Sha256::digest(&bytes))
                ))
                .is_none()
        );
    }
}
