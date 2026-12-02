#[cfg(target_os = "android")]
mod android_host;
#[cfg(target_os = "android")]
mod android_icon;
#[cfg(target_os = "android")]
mod android_chapters;
#[cfg(target_os = "android")]
mod android_appearance;
#[cfg(target_os = "android")]
mod android_mp4;
#[cfg(target_os = "ios")]
mod ios_mp4;
mod accounts;
mod archive;
mod document_export;
mod original_pixels;
mod export_folder;
mod artwork;
mod collections;
mod comment_drafts;
mod comments;
#[cfg(test)]
mod bridge_contract_tests;
mod discovery;
mod blocked_users;
mod download_settings;
mod download_service;
mod epub;
mod image_cache;
mod novel;
mod novel_style;
mod online_art;
mod online_novel;
mod queue;
mod subscriptions;
mod relations;
mod request_settings;
mod network_routes;
mod proxy_settings;
mod routes;
mod search;
mod search_filters;
mod shared_page;
mod shelf;
mod thumbnail;
mod navigation;
mod help;
mod diagnostics;
mod layout_file;
mod settings_transfer;
mod home_cards;
mod image_search;
mod ugoira;
mod ugoira_folder;
mod work_activity;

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

use online_art::ReaderBook;
type OpenBook = Option<Arc<ReaderBook>>;
type Session = Option<Arc<MobileRuntime>>;
#[cfg(test)]
static RUNTIME_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
static DECODERS: Semaphore = Semaphore::const_new(2);

/// Starts the local Pixeval session independently of opening a document.
#[module]
pub struct MobileSession;

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct SystemAppearance {
    pub dark: bool,
    pub tones: Vec<String>,
}

#[module]
impl MobileSession {
    /// The physical Android host installs the platform-recycled chapter list.
    pub fn supports_native_chapters() -> bool {
        cfg!(target_os = "android")
    }

    /// True only for an Android application host with the registered native renderer.
    pub fn supports_vector_icons() -> bool {
        cfg!(target_os = "android")
    }

    /// Android night mode and, on Android 12+, wallpaper accent tones.
    pub fn observe_appearance(listener: Callback<SystemAppearance>, cx: CallCx<'_>) -> Stop {
        #[cfg(target_os = "android")]
        {
            android_appearance::observe(listener, cx)
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = (listener, cx);
            Stop::new(|| {})
        }
    }

    /// Reopens the profile and lets the download manager recover interrupted work.
    pub async fn start() -> Result<(), String> {
        runtime().await?;
        diagnostics::record("runtime-open");
        Ok(())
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
            .filter(FileFilter::new(nsh_core::t!("search.Manga"), ["cbz", "zip"]));
        let Some(file) = pick_files(request).await.into_iter().next() else {
            return Ok(None);
        };
        if file.status != PickedStatus::Read {
            return Err(nsh_core::t!("gallery.ComicTooLarge"));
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
        global::<OpenBook>().set(Some(Arc::new(ReaderBook::Archive(book))));
        Ok(Some(ComicInfo { title, pages }))
    }

    /// Reads page height/width ratios for the gallery without decoding pixels.
    pub async fn page_ratios() -> Result<Vec<f64>, String> {
        let book = global::<OpenBook>().get_untracked().ok_or_else(|| nsh_core::t!("gallery.ComicClosed"))?;
        blocking(move || book.ratios())
            .await
            .map_err(|e| e.to_string())?
    }

    /// Prepares the original archive entry for the native share sheet.
    pub async fn share_file(page: u32) -> Result<String, String> {
        let profile = accounts::epoch();
        let book = global::<OpenBook>().get_untracked().ok_or_else(|| nsh_core::t!("gallery.ComicClosed"))?;
        let root = accounts::share_root()?;
        let remote = if let ReaderBook::Pixiv(art) = &*book {
            let session = runtime().await?;
            if accounts::epoch() != profile {
                return Err(nsh_core::t!("works.ProfileChanged"));
            }
            Some(online_art::bytes(&session.cache(), art.url(page, true)?).await?)
        } else {
            None
        };
        blocking(move || match (&*book, remote) {
            (ReaderBook::Archive(book), _) => shared_page::prepare(book, page, &root),
            (ReaderBook::Pixiv(art), Some(data)) => {
                shared_page::prepare_bytes(&art.digest, page, &root, &data)
            }
            _ => Err(nsh_core::t!("gallery.OriginalFailed")),
        })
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
    /// Requests original Pixiv pixels for the reader. Gallery thumbnails always use previews.
    #[prop(default = false)]
    pub original: Prop<bool>,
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
    Ok(png_source(&raster_png(width, height, rgba)?))
}

fn raster_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut png = Vec::new();
    PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::Sub)
        .write_image(rgba, width, height, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(png)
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
    let preview = signal(None::<(u64, String, u32, u32, PageImage)>);
    let result = resource(
        move || {
            Some((
                global::<OpenBook>().get()?,
                global::<Session>().get()?,
                props.page.get(),
                props.thumbnail.get(),
                props.original.get(),
                props.reading_width.get(),
            ))
        },
        move |(book, runtime, page, thumbnail, original_quality, reading_width), _| async move {
            let cache = runtime.cache();
            if let ReaderBook::Pixiv(art) = &*book {
                let identity = (accounts::epoch(), art.digest.clone(), page, reading_width);
                let url = art.url(page, original_quality && !thumbnail)?.to_owned();
                let data = online_art::bytes(&cache, &url).await?;
                art.remember_ratio(page, &data);
                let permit = DECODERS.acquire().await.map_err(|e| e.to_string())?;
                let rendered = blocking(move || {
                    let _permit = permit;
                    load_page_image(&cache, &url, thumbnail, reading_width, || Ok(data))
                })
                .await
                .map_err(|e| e.to_string())??;
                if !thumbnail && !original_quality {
                    preview.set(Some((
                        identity.0,
                        identity.1,
                        identity.2,
                        identity.3,
                        rendered.clone(),
                    )));
                }
                return Ok(rendered);
            }
            let permit = DECODERS.acquire().await.map_err(|e| e.to_string())?;
            blocking(move || {
                let _permit = permit;
                let ReaderBook::Archive(book) = &*book else {
                    unreachable!()
                };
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
    display_page(
        result,
        props.reading_width,
        false.into(),
        move || {
            if !props.original.get() {
                return None;
            }
            let current = global::<OpenBook>().get()?;
            let ReaderBook::Pixiv(art) = &*current else {
                return None;
            };
            let (owner, digest, page, width, image) = preview.get()?;
            (owner == accounts::epoch()
                && art.digest == digest
                && props.page.get() == page
                && props.reading_width.get() == width)
                .then_some(image)
        },
        move || {
            let kind = if props.thumbnail.get() {
                "thumbnail"
            } else {
                "page"
            };
            format!("{kind}-{}", props.page.get())
        },
    )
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
    fade_on_android: Prop<bool>,
    preview: impl Fn() -> Option<PageImage> + 'static,
    test_id: impl Fn() -> String + 'static,
) -> impl IntoElement {
    let body = dynamic(move || {
        let page = if result.loading() {
            let Some(fallback) = preview() else {
                return text(nsh_core::t!("gallery.Loading")).into_element();
            };
            Some(fallback)
        } else if let Some(error) = result.error() {
            return text(error).into_element();
        } else {
            result.get()
        };
        match page {
            Some(PageImage::Whole(src)) => {
                let page = image(src)
                    .test_id(&test_id())
                    .object_fit(ResizeMode::Contain)
                    .w_full()
                    .h_full();
                if cfg!(target_os = "android") && !fade_on_android.get() {
                    // Decoded comic thumbnails and page images can appear at full opacity.
                    page.fade_duration(0.0).into_element()
                } else {
                    page.into_element()
                }
            }
            Some(PageImage::Strips(strips)) => view()
                .w_full()
                .test_id(&format!("long-{}", test_id()))
                .children(strips.into_iter().map(|(src, height)| {
                    let strip = image(src)
                        .object_fit(ResizeMode::Stretch)
                        .w_full()
                        .h(px(height));
                    if cfg!(target_os = "android") {
                        strip.fade_duration(0.0)
                    } else {
                        strip
                    }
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
        .module::<navigation::MobileNavigation>()
        .module::<help::MobileHelp>()
        .register::<help::HelpDocument>()
        .module::<diagnostics::Diagnostics>()
        .module::<home_cards::HomeCards>()
        .module::<settings_transfer::SettingsTransfer>()
        .module::<image_search::ImageSearch>()
        .module::<download_settings::DownloadSettings>()
        .module::<collections::PixivCollections>()
        .module::<comments::PixivComments>()
        .register::<discovery::DiscoveryCover>()
        .module::<image_cache::ReaderImageCache>()
        .module::<queue::DownloadQueue>()
        .module::<request_settings::RequestSettings>()
        .module::<network_routes::NetworkRoutes>()
        .module::<proxy_settings::ProxySettings>()
        .module::<routes::PixivLinks>()
        .module::<relations::PixivRelations>()
        .module::<search::PixivSearch>()
        .module::<work_activity::WorkActivity>()
        .module::<artwork::DownloadedArt>()
        .module::<document_export::DocumentExport>()
        .module::<original_pixels::OriginalPixels>()
        .register::<original_pixels::PixelTile>()
        .module::<export_folder::ExportFolder>()
        .register::<artwork::ArtworkImage>()
        .module::<shelf::Bookshelf>()
        .module::<Manga>()
        .register::<ComicPage>()
        .module::<novel::Novel>()
        .module::<online_novel::OnlineNovel>()
        .module::<online_art::OnlineArt>()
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


#[native_components(android)]
fn components(components: &nsh::Components) {
    android_icon::register(components);
    android_chapters::register(components);
}
