use crate::{
    accounts::{epoch, profile::AccountRequest},
    epub::Epub,
    novel::{self, NovelInfo},
};
use nsh_core::prelude::*;
use pixeval_mako::NovelContent;
use pixeval_novel::{NovelEpubMetadataDto, build_epub_from_text};
use std::{collections::HashMap, path::Path};

fn book(content: NovelContent, directory: &Path, offline: bool) -> Result<Epub, String> {
    let id = content.id;
    if id <= 0 || content.text.trim().is_empty() {
        return Err("此小说没有可读正文".into());
    }
    let mut urls = HashMap::new();
    let mut assets = HashMap::new();
    // The first download asset is the cover. Only inline artwork belongs in reading pages.
    for file in pixeval_download::plan::novel_image_files(&content, "")
        .into_iter()
        .skip(1)
    {
        if !crate::discovery::preview_url(&file.url) {
            continue;
        }
        let Some(name) = Path::new(&file.destination)
            .file_name()
            .and_then(|n| n.to_str())
        else {
            continue;
        };
        urls.insert(format!("OEBPS/images/{name}"), file.url);
        assets.insert(name.to_owned(), Vec::new());
    }
    let title = if content.title.trim().is_empty() {
        format!("小说 {id}")
    } else {
        content.title
    };
    let bytes = build_epub_from_text(
        NovelEpubMetadataDto {
            id,
            title: title.clone(),
            language: content.language,
            ..Default::default()
        },
        content.text,
        assets,
    )
    .map_err(|e| e.to_string())?;
    let mut book = Epub::open(&bytes, directory, title)?;
    book.digest = format!("pixiv-novel-{id}");
    book.online_images = urls;
    book.offline = offline;
    Ok(book)
}

#[derive(Clone)]
struct Opening(tokio::sync::watch::Sender<u64>);
impl Default for Opening {
    fn default() -> Self {
        Self(tokio::sync::watch::channel(0).0)
    }
}

/// Opens an authenticated Pixiv novel or the active profile's cached text in the native chapter reader.
#[module]
pub struct OnlineNovel;
#[module]
impl OnlineNovel {
    /// Downloads structured text or reads it from the profile cache without contacting Pixiv.
    pub async fn open(
        uid: String,
        work: String,
        offline: bool,
    ) -> Result<Option<NovelInfo>, String> {
        let opening = global::<Opening>().get_untracked().0;
        opening.send_modify(|v| *v = v.wrapping_add(1));
        let mut cancel = opening.subscribe();
        let revision = epoch();
        let id = work
            .parse::<i64>()
            .ok()
            .filter(|id| *id > 0)
            .ok_or("无效的小说 ID")?;
        let auth = AccountRequest::start(&uid).await?;
        let (cache, directory) = auth
            .local(|session| Ok((session.cache(), session.directories().cache)))
            .await?;
        let key = format!("online-novel:v1:{id}");
        let result = tokio::select! {
            biased;
            _ = cancel.changed() => return Ok(None),
            result = async {
                let content: NovelContent = if offline {
                    let cache = cache.clone();
                    let key = key.clone();
                    blocking(move || {
                        let data = cache.get(key).ok_or("此资料没有这本小说的阅读缓存")?;
                        serde_json::from_slice(&data).map_err(|_|"阅读缓存损坏，请重新在线打开")
                    }).await.map_err(|e|e.to_string())??
                } else {auth.complete(auth.client.get_novel_content_structured(id)).await?};
                if content.id != id { return Err("返回的小说 ID 不匹配".to_owned()) }
                blocking(move || {
                    let cached = (!offline).then(||serde_json::to_vec(&content)).transpose().map_err(|e|e.to_string())?;
                    let opened = book(content, Path::new(&directory), offline)?;
                    if let Some(cached) = cached { cache.put(key, cached).map_err(|e|e.to_string())?; }
                    Ok::<_,String>(opened)
                }).await.map_err(|e|e.to_string())?
            } => result
        };
        if revision != epoch() || cancel.has_changed().unwrap_or(true) {
            return Ok(None);
        }
        Ok(Some(novel::select(result?)))
    }

    /// Releases a pending fetch when the originating detail page closes.
    pub fn cancel(_cx: &mut ModuleCx) {
        global::<Opening>()
            .get_untracked()
            .0
            .send_modify(|v| *v = v.wrapping_add(1));
    }
}

#[test]
fn reading_an_online_novel_resolves_only_the_selected_chapters_images_and_reuses_cached_bytes() {
    let _single_runtime = crate::RUNTIME_TEST.lock().unwrap();
    use crate::epub::ParagraphAnchor;
    use pixeval_mako::{NovelImage, NovelImageUrls};
    let dir = tempfile::tempdir().unwrap();
    let runtime = crate::open_runtime(dir.path()).unwrap();
    let source = |id| format!("https://i.pximg.net/fixture/{id}.png");
    let content = NovelContent {
        id: 9007199254740993,
        title: "海边".into(),
        text: "[chapter:朝][[rb:空 > そら]][uploadimage:42][newpage][chapter:夜][uploadimage:43]"
            .into(),
        images: [42_i64, 43]
            .map(|id| NovelImage {
                novel_image_id: id,
                urls: NovelImageUrls {
                    original: source(id),
                    ..Default::default()
                },
                ..Default::default()
            })
            .to_vec(),
        ..Default::default()
    };
    let reader = book(content.clone(), dir.path(), false).unwrap();
    assert_eq!(reader.chapter_titles, ["朝", "夜"]);
    assert_eq!(reader.chapter_images(0).unwrap(), [source(42)]);
    assert_eq!(reader.chapter_images(1).unwrap(), [source(43)]);
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(2, 2, image::Rgb([40, 120, 160]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    runtime.cache().put(source(42), png.into_inner()).unwrap();
    let offline = book(content, dir.path(), true).unwrap();
    assert_eq!(offline.digest, reader.digest);
    let render = |page| {
        offline
            .render(
                page,
                &runtime,
                ParagraphAnchor::default(),
                1,
                &Default::default(),
            )
            .unwrap()
    };
    assert!(render(0).contains("data:image/png;base64,"));
    assert!(render(0).contains("<ruby>"));
    assert!(render(1).contains("无法显示插图"));
    assert!(
        runtime
            .downloads()
            .current_page_snapshot()
            .ordinary_items
            .is_empty()
    );
}
