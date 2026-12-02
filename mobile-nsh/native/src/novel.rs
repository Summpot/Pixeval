use crate::{
    archive::MAX_ARCHIVE_BYTES,
    epub::{Epub, ParagraphAnchor},
    novel_style::NovelAppearance,
    runtime,
};
use nsh_core::file_dialog::FileFilter;
use nsh_core::picker::{FilePickRequest, PickedStatus};
use nsh_core::prelude::*;
use nsh_core::storage::Storage;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;

type OpenNovel = Option<Arc<Epub>>;

pub(super) fn reset_account() {
    global::<OpenNovel>().set(None);
    global::<Option<NovelAppearance>>().set(None);
    global::<crate::OpenBook>().set(None);
    crate::ugoira::release();
}

pub(super) fn select(mut book: Epub) -> NovelInfo {
    let local = ReadingPosition::stored(&book).map(|position| position.page);
    let cloud = book.origin.as_ref().and_then(|origin| origin.marker);
    let page = if book.offline { local.or(cloud) } else { cloud.or(local) };
    let info = NovelInfo {
        sync_marker: book.origin.is_some() && !book.offline,
        lookup_marker: book.origin.is_some() && !book.offline && cloud.is_none(),
        identity: book.digest.clone(),
        series: None,
        title: book.title.clone(),
        chapter_titles: std::mem::take(&mut book.chapter_titles),
        pages: book.pages.len() as u32,
        start: page.unwrap_or_default(),
    };
    global::<OpenNovel>().set(Some(Arc::new(book)));
    info
}

#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct NovelInfo {
    pub sync_marker: bool,
    pub lookup_marker: bool,
    pub identity: String,
    pub series: Option<crate::online_novel::ReaderSeries>,
    pub title: String,
    pub chapter_titles: Vec<String>,
    pub pages: u32,
    pub start: u32,
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
struct ReadingPosition {
    page: u32,
    anchor: ParagraphAnchor,
}

impl ReadingPosition {
    fn load(book: &Epub) -> Self {
        Self::stored(book).unwrap_or_default()
    }
    fn stored(book: &Epub) -> Option<Self> {
        Storage::get_item(&crate::accounts::scoped_key(format!(
            "epub-position:{}",
            book.digest
        )))
        .and_then(|value| serde_json::from_str::<Self>(&value).ok())
        .filter(|p| (p.page as usize) < book.pages.len() && p.anchor.valid())
    }

    fn save(self, book: &Epub) -> bool {
        Storage::set_item(
            crate::accounts::scoped_key(format!("epub-position:{}", book.digest)),
            serde_json::json!(self).to_string(),
        )
        .is_ok()
    }
}

pub(super) fn opened(identity: &str) -> Result<Arc<Epub>, String> {
    global::<OpenNovel>()
        .get_untracked()
        .filter(|book| book.digest == identity)
        .ok_or_else(|| nsh_core::t!("gallery.BookChanged"))
}

/// Opens Pixeval's exported EPUB novels for offline reading.
#[module]
pub struct Novel;

#[module]
impl Novel {
    /// Stages a portable copy of the currently open novel for the system share or save picker.
    pub async fn export(identity: String, format: String) -> Result<String, String> {
        let owner = crate::accounts::epoch();
        let book = opened(&identity)?;
        if !matches!(format.as_str(), "txt" | "md" | "html" | "epub") {
            return Err(nsh_core::t!("gallery.UnknownFormat"));
        }
        let shared = crate::accounts::share_root()?;
        if format != "txt" && !book.offline && !book.online_images.is_empty() {
            let cache = runtime().await?.cache();
            for url in book.online_images.values() {
                if owner != crate::accounts::epoch() || !Arc::ptr_eq(&opened(&identity)?, &book) {
                    return Err(nsh_core::t!("gallery.BookChanged"));
                }
                cache.get_or_fetch(url.clone(), Some("https://www.pixiv.net/".into()), None)
                    .await.map_err(|_| nsh_core::t!("gallery.IllustrationOffline"))?;
            }
        }
        if !Arc::ptr_eq(&opened(&identity)?, &book) { return Err(nsh_core::t!("gallery.BookChanged")); }
        crate::accounts::edit_profile(owner, move |rt| book.export_file(&format, &shared, rt)).await
    }

    /// Android 8.0 can dispatch accessibility changes to a detached dialog root.
    /// Keep the reader's temporary panels in the activity window on that release.
    pub fn use_activity_panels(_cx: &mut ModuleCx) -> bool {
        os() == nsh_core::platform::Os::Android && os_version().0 == 26
    }

    /// Returns the reader's saved type and color preferences.
    pub async fn appearance() -> NovelAppearance {
        NovelAppearance::load()
    }

    /// Applies a validated appearance to the active reader and future books.
    pub async fn set_appearance(value: NovelAppearance) -> Result<(), String> {
        value.save()?;
        global::<Option<NovelAppearance>>().set(Some(value));
        Ok(())
    }

    /// Reads the package metadata and spine in the selected EPUB.
    pub async fn open() -> Result<Option<NovelInfo>, String> {
        let profile = crate::accounts::epoch();
        let request = FilePickRequest::default()
            .max_size(MAX_ARCHIVE_BYTES)
            .filter(FileFilter::new(nsh_core::t!("search.Novel"), ["epub"]));
        let Some(file) = pick_files(request).await.into_iter().next() else {
            return Ok(None);
        };
        if file.status != PickedStatus::Read {
            return Err(nsh_core::t!("gallery.NovelTooLarge"));
        }
        if crate::accounts::epoch() != profile {
            return Ok(None);
        }
        let runtime = runtime().await?;
        if crate::accounts::epoch() != profile {
            return Ok(None);
        }
        let book = blocking(move || {
            Epub::open(
                file.data.bytes(),
                Path::new(&runtime.directories().cache),
                file.name,
            )
        })
        .await
        .map_err(|e| e.to_string())??;
        if crate::accounts::epoch() != profile {
            return Ok(None);
        }
        Ok(Some(select(book)))
    }

    /// Releases the EPUB when its reader leaves the navigation stack.
    pub fn close(_cx: &mut ModuleCx) {
        global::<OpenNovel>().set(None);
    }
}

#[derive(Debug, Clone, PartialEq, Props)]
pub struct NovelPageProps {
    /// Zero-based position in the EPUB spine.
    pub page: Prop<u32>,
    /// Ignores a previous reader's page value while the next book is selected.
    #[prop(default)]
    pub identity: Prop<String>,
}

#[derive(Debug, Clone, PartialEq, Event)]
pub enum NovelPageEvent {
    /// An internal link points to this position in the spine.
    Jump(u32),
    /// A web link chosen from the currently displayed chapter.
    Link(String),
}

#[derive(Deserialize)]
struct PageMessage {
    document: u32,
    #[serde(flatten)]
    action: PageAction,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum PageAction {
    Reload(u32),
    Jump(u32),
    Link(u32),
    Anchor(ParagraphAnchor),
    Ready(bool),
    Font(bool),
    Fontpart(u32),
}

struct ReaderDocument {
    html: Arc<String>,
    text_body: Option<std::ops::Range<usize>>,
    book: Arc<Epub>,
    page: u32,
    generation: u32,
    links: Vec<String>,
    anchor: ParagraphAnchor,
    css: String,
}

/// Displays one chapter, including ruby annotations and book-local images.
#[component]
pub fn NovelPage(props: NovelPageProps, cx: Scope<NovelPageEvent>) -> impl IntoElement {
    let save_failed = signal(false);
    let font_failed = signal(false);
    let web_error = signal(None::<String>);
    let document = stored(0_u32);
    let bundled_font = stored(false);
    let web = element_ref();
    let apply_appearance = move |style: NovelAppearance| {
        bundled_font.replace(style.font == "noto-sans-sc");
        if !bundled_font.get() { font_failed.set(false); }
        web.post_message(
            serde_json::json!({ "document": document.get(), "css": style.css() }).to_string(),
        );
    };
    effect(move || {
        if let Some(style) = global::<Option<NovelAppearance>>().get() {
            apply_appearance(style);
        }
    });
    let page = props.page;
    let os_is_android = os() == nsh_core::platform::Os::Android;
    let result = resource(
        move || {
            let book = global::<OpenNovel>().get()?;
            let expected = props.identity.get();
            if !expected.is_empty() && expected != book.digest { return None; }
            let page = page.get();
            let next = document.get().wrapping_add(1);
            document.replace(next);
            web_error.set(None);
            font_failed.set(false);
            let saved = ReadingPosition::load(&book);
            let anchor = if saved.page == page {
                saved.anchor
            } else {
                let position = ReadingPosition {
                    page,
                    ..Default::default()
                };
                save_failed.set(!position.save(&book));
                position.anchor
            };
            let style = global::<Option<NovelAppearance>>()
                .get_untracked()
                .unwrap_or_else(NovelAppearance::load);
            bundled_font.replace(style.font == "noto-sans-sc");
            Some((
                book,
                global::<crate::Session>().get()?,
                page,
                anchor,
                next,
                style,
            ))
        },
        move |(book, runtime, page, anchor, next, style), _| async move {
            if !book.online_images.is_empty() && !book.offline {
                let source = book.clone();
                let urls = blocking(move || source.chapter_images(page))
                    .await
                    .map_err(|e| e.to_string())??;
                let cache = runtime.cache();
                let mut received = 0usize;
                for url in urls {
                    if received >= crate::epub::MAX_IMAGE_BYTES_PER_PAGE {
                        break;
                    }
                    if let Ok(bytes) = cache
                        .get_or_fetch(url, Some("https://www.pixiv.net/".into()), None)
                        .await
                    {
                        received = received.saturating_add(bytes.len());
                    }
                }
            }
            blocking(move || {
                let chapter = book.render_chapter(page, &runtime, anchor, next, &style)?;
                // Embedded illustrations and large documents stay on the full-document path.
                let text_body = (os_is_android && style.font != "noto-sans-sc"
                    && chapter.body.len() <= 32 * 1024
                    && !chapter.html[chapter.body.clone()].contains("<img "))
                    .then_some(chapter.body);
                Ok::<_, String>(ReaderDocument {
                    html: Arc::new(chapter.html), text_body, book, page, generation: next,
                    links: chapter.links, anchor, css: style.css(),
                })
            })
            .await
            .map_err(|e| e.to_string())?
        },
    );
    let source = signal(Arc::new(String::new()));
    let source_generation = stored(0_u32);
    let loaded = stored(None::<(std::sync::Weak<Epub>, u32)>);
    let pending = stored(None::<(u32, u32)>);
    let navigate = move |target: &ReaderDocument| {
        loaded.replace(None);
        pending.replace(None);
        source_generation.replace(target.generation);
        source.set(target.html.clone());
    };
    effect(move || result.with(|value| {
        let Some(target) = value else { return };
        if target.generation != document.get() { return; }
        let previous = loaded.replace(None);
        if let Some(range) = &target.text_body
            && let Some((book, from)) = previous
            && book.ptr_eq(&Arc::downgrade(&target.book))
            && !bundled_font.get()
        {
            let to = target.generation;
            pending.replace(Some((from, to)));
            web.post_message(serde_json::json!({
                "from": from, "document": to, "body": &target.html[range.clone()],
                "css": target.css, "anchor": target.anchor,
            }).to_string());
            // If the old renderer or its message is lost, navigate to the current full source.
            set_timeout(std::time::Duration::from_millis(600), move || {
                if pending.get() == Some((from, to)) && document.get() == to {
                    result.with(|value| { if let Some(target) = value { navigate(target); } });
                }
            });
        } else {
            navigate(target);
        }
    }));
    let status = computed(move || {
        if let Some(error) = web_error.get() {
            return Some(error);
        }
        if !result.loading()
            && let Some(error) = result.error()
        {
            return Some(error);
        }
        result.with(|value| value.is_none().then(|| nsh_core::t!("gallery.Loading")))
    });
    view()
        .flex_1()
        .child(dynamic(move || {
            if let Some(message) = status.get() {
                loaded.replace(None);
                pending.replace(None);
                return text(message).into_element();
            }
            const READER_ORIGIN: &str = "https://pixeval-reader.invalid";
            web_view_html(move || {
                let current = source.get();
                if current.is_empty() {
                    result.with(|r| r.unwrap().html.as_ref().clone())
                } else {
                    current.as_ref().clone()
                }
            }, Some(READER_ORIGIN))
                .allow_origin(READER_ORIGIN)
                .element_ref(&web)
                .flex_1()
                .zoomable(true)
                .test_id("novel-page")
                .label(move || -> SharedString {
                    result.with(|r| nsh_core::t!("gallery.PageBody", page = r.unwrap().page + 1).into())
                })
                .on_error(move |message: &str| {
                    web_error.set(Some(nsh_core::t!("gallery.ChapterFailed", message = message)))
                })
                .on_message(move |message: &str| {
                    let Ok(message) = serde_json::from_str::<PageMessage>(message) else {
                        return;
                    };
                    result.with(|r| {
                        let Some(target) = r else { return };
                        let ReaderDocument { book, page: shown, links, generation, .. } = target;
                        if *generation != document.get() || *shown != page.get_untracked()
                            || !global::<OpenNovel>().get_untracked().is_some_and(|active| Arc::ptr_eq(&active, book))
                        { return; }
                        if message.document != *generation {
                            // The WebView may have reloaded its original full source independently.
                            let original_loaded = matches!(message.action, PageAction::Ready(true))
                                && message.document == source_generation.get();
                            let rejected = matches!(message.action, PageAction::Reload(next)
                                if pending.get() == Some((message.document, next)) && next == *generation);
                            if original_loaded || rejected { navigate(target); }
                            return;
                        }
                        match message.action {
                            PageAction::Fontpart(index) if bundled_font.get() => {
                                if let Some(payload) = crate::novel_style::font_chunk(index, document.get()) {
                                    web.post_message(payload);
                                }
                            }
                            PageAction::Font(loaded) if bundled_font.get() => font_failed.set(!loaded),
                            PageAction::Ready(true) => {
                                pending.replace(None);
                                if target.text_body.is_some() {
                                    loaded.replace(Some((Arc::downgrade(book), *generation)));
                                }
                                // An edit may have arrived while this chapter was rendering.
                                if let Some(style) =
                                    global::<Option<NovelAppearance>>().get_untracked()
                                {
                                    apply_appearance(style);
                                }
                            }
                            PageAction::Jump(target) if (target as usize) < book.pages.len() => {
                                cx.emit(NovelPageEvent::Jump(target));
                            }
                            PageAction::Link(index) => {
                                if let Some(url) = links.get(index as usize) {
                                    cx.emit(NovelPageEvent::Link(url.clone()));
                                }
                            }
                            PageAction::Anchor(anchor) if anchor.valid() => {
                                save_failed.set(
                                    !ReadingPosition {
                                        page: *shown,
                                        anchor,
                                    }
                                    .save(book),
                                );
                            }
                            _ => {}
                        }
                    });
                })
                .into_element()
        }))
        .child(dynamic(move || {
            if font_failed.get() {
                text(nsh_core::t!("gallery.FontFallback")).into_element()
            } else { view().into_element() }
        }))
        .child(dynamic(move || {
            if save_failed.get() {
                text(nsh_core::t!("gallery.PositionFailed")).into_element()
            } else {
                view().into_element()
            }
        }))
}
