mod archive;

use archive::{Comic, MAX_ARCHIVE_BYTES, decode_page};
use nsh_core::element::ImageSrc;
use nsh_core::file_dialog::FileFilter;
use nsh_core::picker::{FilePickRequest, PickedStatus};
use nsh_core::prelude::*;
use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use std::path::Path;
use std::sync::Arc;
use tokio::sync::Semaphore;

type OpenBook = Option<Arc<Comic>>;
type Session = Option<Arc<MobileRuntime>>;
static DECODERS: Semaphore = Semaphore::const_new(2);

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
        let request = FilePickRequest::default()
            .max_size(MAX_ARCHIVE_BYTES)
            .filter(FileFilter::new("漫画", ["cbz", "zip"]));
        let Some(file) = pick_files(request).await.into_iter().next() else {
            return Ok(None);
        };
        if file.status != PickedStatus::Read {
            return Err("漫画文件超过 64 MiB".into());
        }
        let root = data_dir().ok_or("宿主未提供应用私有目录")?;
        let session = global::<Session>();
        let runtime = match session.get_untracked() {
            Some(runtime) => runtime,
            None => {
                let runtime = blocking(move || open_runtime(&root))
                    .await
                    .map_err(|e| e.to_string())??;
                session.set(Some(runtime.clone()));
                runtime
            }
        };
        let title = file.name;
        let book = blocking(move || {
            Comic::open(file.data.bytes(), Path::new(&runtime.directories().cache))
        })
        .await
        .map_err(|e| e.to_string())??;
        let pages = book.page_count();
        global::<OpenBook>().set(Some(Arc::new(book)));
        Ok(Some(ComicInfo { title, pages }))
    }

    /// Releases the current archive when leaving its gallery.
    pub fn close(_cx: &mut ModuleCx) {
        global::<OpenBook>().set(None);
    }
}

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
            ))
        },
        |(book, runtime, page, thumbnail), _| async move {
            let permit = DECODERS.acquire().await.map_err(|e| e.to_string())?;
            blocking(move || {
                let _permit = permit;
                let key = format!("comic:{}:{page}", book.digest);
                let cache = runtime.cache();
                let bytes = match cache.get(key.clone()) {
                    Some(bytes) => bytes,
                    None => {
                        let bytes = book.read_page(page)?;
                        cache.put(key, bytes.clone()).map_err(|e| e.to_string())?;
                        bytes
                    }
                };
                let image = decode_page(&bytes, if thumbnail { 256 } else { 2560 })?.into_rgba8();
                Ok::<_, String>(ImageSrc::rgba(
                    image.width(),
                    image.height(),
                    image.into_raw(),
                ))
            })
            .await
            .map_err(|e| e.to_string())?
        },
    );
    view().flex_1().child(dynamic(move || {
        if result.loading() {
            return text("载入中…").into_element();
        }
        if let Some(error) = result.error() {
            return text(error).into_element();
        }
        match result.get() {
            Some(src) => image(src)
                .test_id(&format!(
                    "{}-{}",
                    if props.thumbnail.get() {
                        "thumbnail"
                    } else {
                        "page"
                    },
                    props.page.get()
                ))
                .object_fit(ResizeMode::Contain)
                .w_full()
                .h_full()
                .into_element(),
            None => view().into_element(),
        }
    }))
}

#[native_module("pixeval/reader")]
fn reader(registry: &mut Registry) {
    registry.module::<Manga>().register::<ComicPage>();
}
