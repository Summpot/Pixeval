use crate::{ComicInfo, archive::MAX_ARCHIVE_BYTES, epub::Epub, runtime};
use nsh_core::file_dialog::FileFilter;
use nsh_core::picker::{FilePickRequest, PickedStatus};
use nsh_core::prelude::*;
use std::path::Path;
use std::sync::Arc;

type OpenNovel = Option<Arc<Epub>>;

/// Opens Pixeval's exported EPUB novels for offline reading.
#[module]
pub struct Novel;

#[module]
impl Novel {
    /// Reads the package metadata and spine in the selected EPUB.
    pub async fn open() -> Result<Option<ComicInfo>, String> {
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
        let info = ComicInfo {
            title: book.title.clone(),
            pages: book.pages.len() as u32,
        };
        global::<OpenNovel>().set(Some(Arc::new(book)));
        Ok(Some(info))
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
    let result = resource(
        move || {
            Some((
                global::<OpenNovel>().get()?,
                global::<crate::Session>().get()?,
                props.page.get(),
            ))
        },
        |(book, runtime, page), _| async move {
            blocking(move || book.render(page, &runtime))
                .await
                .map_err(|e| e.to_string())?
        },
    );
    let error = signal(String::new());
    view().flex_1().child(dynamic(move || {
        if result.loading() {
            return text("载入中…").into_element();
        }
        if let Some(error) = result.error() {
            return text(error).into_element();
        }
        if !error.get().is_empty() {
            return text(error.get()).into_element();
        }
        let Some(html) = result.get() else {
            return view().into_element();
        };
        web_view_html(html, None)
            .flex_1()
            .zoomable(true)
            .test_id(&format!("novel-page-{}", props.page.get()))
            .on_error(move |message: &str| error.set(format!("无法显示章节：{message}")))
            .on_message(move |message: &str| {
                if let Ok(page) = message.parse::<u32>()
                    && global::<OpenNovel>()
                        .get_untracked()
                        .is_some_and(|book| (page as usize) < book.pages.len())
                {
                    cx.emit(NovelPageEvent::Jump(page));
                }
            })
            .into_element()
    }))
}
