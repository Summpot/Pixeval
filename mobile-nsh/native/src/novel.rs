use crate::{
    archive::MAX_ARCHIVE_BYTES,
    epub::{Epub, ParagraphAnchor},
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

pub(super) fn select(mut book: Epub) -> NovelInfo {
    let info = NovelInfo {
        title: book.title.clone(),
        chapter_titles: std::mem::take(&mut book.chapter_titles),
        pages: book.pages.len() as u32,
        start: ReadingPosition::load(&book).page,
    };
    global::<OpenNovel>().set(Some(Arc::new(book)));
    info
}

#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct NovelInfo {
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
        Storage::get_item(&format!("epub-position:{}", book.digest))
            .and_then(|value| serde_json::from_str::<Self>(&value).ok())
            .filter(|p| (p.page as usize) < book.pages.len() && p.anchor.offset <= 1000)
            .unwrap_or_default()
    }

    fn save(self, book: &Epub) -> bool {
        Storage::set_item(
            format!("epub-position:{}", book.digest),
            serde_json::json!(self).to_string(),
        )
        .is_ok()
    }
}

/// Opens Pixeval's exported EPUB novels for offline reading.
#[module]
pub struct Novel;

#[module]
impl Novel {
    /// Reads the package metadata and spine in the selected EPUB.
    pub async fn open() -> Result<Option<NovelInfo>, String> {
        let request = FilePickRequest::default()
            .max_size(MAX_ARCHIVE_BYTES)
            .filter(FileFilter::new("小说", ["epub"]));
        let Some(file) = pick_files(request).await.into_iter().next() else {
            return Ok(None);
        };
        if file.status != PickedStatus::Read {
            return Err("小说文件超过 64 MiB".into());
        }
        let runtime = runtime().await?;
        let book = blocking(move || {
            Epub::open(
                file.data.bytes(),
                Path::new(&runtime.directories().cache),
                file.name,
            )
        })
        .await
        .map_err(|e| e.to_string())??;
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
}

#[derive(Debug, Clone, PartialEq, Event)]
pub enum NovelPageEvent {
    /// An internal link points to this position in the spine.
    Jump(u32),
}

/// Displays one chapter, including ruby annotations and book-local images.
#[component]
pub fn NovelPage(props: NovelPageProps, cx: Scope<NovelPageEvent>) -> impl IntoElement {
    let save_failed = signal(false);
    let result = resource(
        move || {
            let book = global::<OpenNovel>().get()?;
            let page = props.page.get();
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
            Some((book, global::<crate::Session>().get()?, page, anchor))
        },
        |(book, runtime, page, anchor), _| async move {
            blocking(move || {
                let html = book.render(page, &runtime, anchor)?;
                Ok::<_, String>((html, book, page))
            })
            .await
            .map_err(|e| e.to_string())?
        },
    );
    let error = signal(String::new());
    view()
        .flex_1()
        .child(dynamic(move || {
            if result.loading() {
                return text("载入中…").into_element();
            }
            if let Some(error) = result.error() {
                return text(error).into_element();
            }
            if !error.get().is_empty() {
                return text(error.get()).into_element();
            }
            let Some((html, book, page)) = result.get() else {
                return view().into_element();
            };
            web_view_html(html, None)
                .flex_1()
                .zoomable(true)
                .test_id(&format!("novel-page-{}", props.page.get()))
                .on_error(move |message: &str| error.set(format!("无法显示章节：{message}")))
                .on_message(move |message: &str| {
                    if !global::<OpenNovel>()
                        .get_untracked()
                        .is_some_and(|active| Arc::ptr_eq(&active, &book))
                    {
                        return;
                    }
                    if let Ok(target) = message.parse::<u32>() {
                        if (target as usize) < book.pages.len() {
                            cx.emit(NovelPageEvent::Jump(target));
                        }
                    } else if let Ok(anchor) = serde_json::from_str::<ParagraphAnchor>(message)
                        && anchor.offset <= 1000
                        && ReadingPosition::load(&book).page == page
                    {
                        save_failed.set(!ReadingPosition { page, anchor }.save(&book));
                    }
                })
                .into_element()
        }))
        .child(dynamic(move || {
            if save_failed.get() {
                text("无法在本机保存阅读进度").into_element()
            } else {
                view().into_element()
            }
        }))
}
