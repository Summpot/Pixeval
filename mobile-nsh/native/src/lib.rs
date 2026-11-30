mod accounts;
mod archive;
mod artwork;
mod collections;
mod comments;
mod comment_drafts;
mod discovery;
mod blocked_users;
mod download_settings;
mod epub;
mod image_cache;
mod novel;
mod online_novel;
mod novel_style;
mod queue;
mod subscriptions;
mod request_settings;
mod routes;
mod relations;
mod search;
mod search_filters;
mod work_activity;
mod shared_page;
mod shelf;
mod thumbnail;
mod ugoira;
mod ugoira_folder;

use archive::{Comic, MAX_ARCHIVE_BYTES, decode_page};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::ImageEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use nsh_core::element::ImageSrc;
use nsh_core::file_dialog::FileFilter;
use nsh_core::picker::{FilePickRequest, PickedStatus};
use nsh_core::prelude::*;
#[cfg(test)]
use pixeval_native::app::mobile::MobileDirectories;
use pixeval_native::app::mobile::MobileRuntime;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::Semaphore;

type OpenBook = Option<Arc<Comic>>;
type Session = Option<Arc<MobileRuntime>>;
#[cfg(test)]
static RUNTIME_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
static DECODERS: Semaphore = Semaphore::const_new(2);

/// Starts the local Pixeval session independently of opening a document.
#[module]
pub struct MobileSession;

#[module]
impl MobileSession {
    /// Reopens the profile and lets the download manager recover interrupted work.
    pub async fn start() -> Result<(), String> {
        runtime().await.map(|_| ())
    }
}

#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct ComicInfo {
    pub title: String,
    pub pages: u32,
}

/// Opens local comic archives in the system document picker.
#[module]
pub struct Manga;

#[module]
impl Manga {
    /// Opens the selected archive and returns its page count, or null on cancellation.
    pub async fn open() -> Result<Option<ComicInfo>, String> {
        let profile = crate::accounts::epoch();
        let request = FilePickRequest::default()
            .max_size(MAX_ARCHIVE_BYTES)
            .filter(FileFilter::new("漫画", ["cbz", "zip"]));
        let Some(file) = pick_files(request).await.into_iter().next() else {
            return Ok(None);
        };
        if file.status != PickedStatus::Read {
            return Err("漫画文件超过 64 MiB".into());
        }
        if crate::accounts::epoch() != profile {
            return Ok(None);
        }
        let runtime = runtime().await?;
        if crate::accounts::epoch() != profile {
            return Ok(None);
        }
        let title = file.name;
        let book = blocking(move || {
            Comic::open(file.data.bytes(), Path::new(&runtime.directories().cache))
        })
        .await
        .map_err(|e| e.to_string())??;
        if crate::accounts::epoch() != profile {
            return Ok(None);
        }
        let pages = book.page_count();
        global::<OpenBook>().set(Some(Arc::new(book)));
        Ok(Some(ComicInfo { title, pages }))
    }

    /// Reads page height/width ratios for the gallery without decoding pixels.
    pub async fn page_ratios() -> Result<Vec<f64>, String> {
        let book = global::<OpenBook>().get_untracked().ok_or("漫画已关闭")?;
        blocking(move || book.page_ratios())
            .await
            .map_err(|e| e.to_string())?
    }

    /// Prepares the original archive entry for the native share sheet.
    pub async fn share_file(page: u32) -> Result<String, String> {
        let book = global::<OpenBook>().get_untracked().ok_or("漫画已关闭")?;
        let root = accounts::share_root()?;
        blocking(move || shared_page::prepare(&book, page, &root))
            .await
            .map_err(|e| e.to_string())?
    }

    /// Releases the current archive when leaving its gallery.
    pub fn close(_cx: &mut ModuleCx) {
        global::<OpenBook>().set(None);
    }
}

async fn runtime() -> Result<Arc<MobileRuntime>, String> {
    accounts::runtime().await
}

#[cfg(test)]
fn open_runtime(root: &Path) -> Result<Arc<MobileRuntime>, String> {
    let path = |child: &str| root.join(child).display().to_string();
    MobileRuntime::open(MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    })
}

#[derive(Debug, Clone, PartialEq, Props)]
pub struct ComicPageProps {
    /// Zero-based index in the open archive.
    pub page: Prop<u32>,
    /// Decode at gallery resolution.
    #[prop(default = false)]
    pub thumbnail: Prop<bool>,
    /// Available width in layout points for vertically scrolling a full page.
    #[prop(default = 0)]
    pub reading_width: Prop<u32>,
}

#[derive(Clone, Debug, PartialEq)]
enum PageImage {
    Whole(ImageSrc),
    Strips(Vec<(ImageSrc, f32)>),
}

// NSH assigns a fresh platform bitmap key to each rgba() buffer. Its image
// loader keys inline PNGs by content, so returning to a page can reuse the
// same bitmap without keeping its Rust pixels alive between visits.
fn png_source(png: &[u8]) -> ImageSrc {
    let mut uri = String::from("data:image/png;base64,");
    STANDARD.encode_string(png, &mut uri);
    ImageSrc::from(uri)
}

fn raster_source(width: u32, height: u32, rgba: &[u8]) -> Result<ImageSrc, String> {
    let mut png = Vec::new();
    PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::Sub)
        .write_image(rgba, width, height, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(png_source(&png))
}

fn render_page(bytes: &[u8], width: u32) -> Result<PageImage, String> {
    let page = decode_page(bytes)?;
    let (w, h) = (page.width(), page.height());
    if width == 0 {
        let edge = 2560;
        let image = if w.max(h) > edge {
            page.thumbnail(edge, edge)
        } else {
            page
        }
        .into_rgba8();
        return Ok(PageImage::Whole(raster_source(
            image.width(),
            image.height(),
            &image,
        )?));
    }
    // Split tall pages into native textures. Bound the decoded display pixels
    // across all strips, keeping the source aspect ratio and avoiding upscaling.
    let scale = (2.0 * f64::from(width) / f64::from(w))
        .min((4_000_000.0 / (f64::from(w) * f64::from(h))).sqrt())
        .min(2048.0 / f64::from(w))
        .min(32768.0 / f64::from(h))
        .min(1.0);
    let image = if scale < 1.0 {
        page.thumbnail(
            (f64::from(w) * scale).round().max(1.0) as u32,
            (f64::from(h) * scale).round().max(1.0) as u32,
        )
    } else {
        page
    }
    .into_rgba8();
    let row = image.width() as usize * 4;
    let points_per_row = width as f32 * (h as f32 / w as f32) / image.height() as f32;
    let strips = image
        .as_raw()
        .chunks(1024 * row)
        .map(|bytes| {
            let rows = (bytes.len() / row) as u32;
            Ok((
                raster_source(image.width(), rows, bytes)?,
                rows as f32 * points_per_row,
            ))
        })
        .collect::<Result<_, String>>()?;
    Ok(PageImage::Strips(strips))
}

/// Displays a cached page from the current archive at gallery or reader resolution.
#[component]
pub fn ComicPage(props: ComicPageProps) -> impl IntoElement {
    let result = resource(
        move || {
            Some((
                global::<OpenBook>().get()?,
                global::<Session>().get()?,
                props.page.get(),
                props.thumbnail.get(),
                props.reading_width.get(),
            ))
        },
        |(book, runtime, page, thumbnail, reading_width), _| async move {
            let permit = DECODERS.acquire().await.map_err(|e| e.to_string())?;
            blocking(move || {
                let _permit = permit;
                let key = format!("comic:{}:{page}", book.digest);
                let cache = runtime.cache();
                let original = || -> Result<Vec<u8>, String> {
                    if let Some(bytes) = cache.get(key.clone()) {
                        Ok(bytes)
                    } else {
                        let bytes = book.read_page(page)?;
                        cache
                            .put(key.clone(), bytes.clone())
                            .map_err(|e| e.to_string())?;
                        Ok(bytes)
                    }
                };
                load_page_image(&cache, &key, thumbnail, reading_width, original)
            })
            .await
            .map_err(|e| e.to_string())?
        },
    );
    display_page(result, props.reading_width, move || {
        let kind = if props.thumbnail.get() {
            "thumbnail"
        } else {
            "page"
        };
        format!("{kind}-{}", props.page.get())
    })
}

fn load_page_image(
    cache: &pixeval_cache::ImageCache,
    key: &str,
    thumbnail: bool,
    width: u32,
    original: impl FnOnce() -> Result<Vec<u8>, String>,
) -> Result<PageImage, String> {
    if thumbnail {
        Ok(PageImage::Whole(png_source(&thumbnail::load(
            cache, key, original,
        )?)))
    } else {
        render_page(&original()?, width)
    }
}

fn display_page(
    result: Resource<PageImage, String>,
    reading_width: Prop<u32>,
    test_id: impl Fn() -> String + 'static,
) -> impl IntoElement {
    let body = dynamic(move || {
        if result.loading() {
            return text("载入中…").into_element();
        }
        if let Some(error) = result.error() {
            return text(error).into_element();
        }
        match result.get() {
            Some(PageImage::Whole(src)) => image(src)
                .test_id(&test_id())
                .object_fit(ResizeMode::Contain)
                .w_full()
                .h_full()
                .into_element(),
            Some(PageImage::Strips(strips)) => view()
                .w_full()
                .test_id(&format!("long-{}", test_id()))
                .children(strips.into_iter().map(|(src, height)| {
                    image(src)
                        .object_fit(ResizeMode::Stretch)
                        .w_full()
                        .h(px(height))
                }))
                .into_element(),
            None => view().into_element(),
        }
    });
    if reading_width.get() > 0 {
        view().w_full().child(body)
    } else {
        view().flex_1().child(body)
    }
}

#[native_module("pixeval/reader")]
fn reader(registry: &mut Registry) {
    registry
        .module::<MobileSession>()
        .module::<accounts::MobileAccounts>()
        .module::<accounts::profile::PixivAccount>()
        .module::<discovery::Discovery>()
        .module::<blocked_users::BlockedUsers>()
        .module::<subscriptions::MobileSubscriptions>()
        .module::<download_settings::DownloadSettings>()
        .module::<collections::PixivCollections>()
        .module::<comments::PixivComments>()
        .register::<discovery::DiscoveryCover>()
        .module::<image_cache::ReaderImageCache>()
        .module::<queue::DownloadQueue>()
        .module::<request_settings::RequestSettings>()
        .module::<routes::PixivLinks>()
        .module::<relations::PixivRelations>()
        .module::<search::PixivSearch>()
        .module::<work_activity::WorkActivity>()
        .module::<artwork::DownloadedArt>()
        .register::<artwork::ArtworkImage>()
        .module::<shelf::Bookshelf>()
        .module::<Manga>()
        .register::<ComicPage>()
        .module::<novel::Novel>()
        .module::<online_novel::OnlineNovel>()
        .register::<novel::NovelPage>()
        .module::<ugoira::Ugoira>()
        .register::<ugoira::UgoiraPlayer>();
}

#[cfg(test)]
mod page_tests {
    use super::*;
    use image::{ImageFormat, Rgba, RgbaImage};
    use std::io::Cursor;

    #[test]
    fn revisiting_a_page_reuses_whole_and_strip_sources_but_changed_pixels_do_not() {
        let mut pixels = RgbaImage::from_pixel(32, 1100, Rgba([21, 87, 52, 129]));
        let encode = |pixels: &RgbaImage| {
            let mut bytes = Cursor::new(Vec::new());
            pixels.write_to(&mut bytes, ImageFormat::Png).unwrap();
            bytes.into_inner()
        };
        let first = encode(&pixels);
        pixels.put_pixel(0, 1099, Rgba([20, 87, 52, 129]));
        let edited = encode(&pixels);
        let whole = render_page(&first, 0).unwrap();
        assert_eq!(whole, render_page(&first, 0).unwrap());
        assert_ne!(whole, render_page(&edited, 0).unwrap());
        let strips = render_page(&first, 64).unwrap();
        assert_eq!(strips, render_page(&first, 64).unwrap());
        let (PageImage::Strips(first), PageImage::Strips(edited)) =
            (strips, render_page(&edited, 64).unwrap())
        else {
            panic!("expected two strips")
        };
        assert_eq!(first.len(), 2);
        assert_eq!(first[0], edited[0]);
        assert_ne!(first[1], edited[1]);
    }
}
