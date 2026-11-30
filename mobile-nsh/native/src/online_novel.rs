use crate::{
    accounts::{epoch, profile::AccountRequest},
    epub::Epub,
    novel::{self, NovelInfo},
};
use nsh_core::prelude::*;
use pixeval_mako::NovelContent;
use pixeval_novel::{NovelEpubMetadataDto, build_epub_from_text};
use std::{collections::HashMap, path::Path};

pub(super) struct OnlineOrigin {
    uid: String,
    work: i64,
    pub(super) marker: Option<u32>,
}

fn marker_index(server_page: i32, pages: usize) -> Option<u32> {
    let index = u32::try_from(server_page.checked_sub(1)?).ok()?;
    ((index as usize) < pages).then_some(index)
}

#[test]
fn cloud_pages_are_one_based_and_must_exist_in_the_current_book() {
    for invalid in [i32::MIN, -1, 0, 4, i32::MAX] {
        assert_eq!(marker_index(invalid, 3), None);
    }
    assert_eq!(marker_index(1, 3), Some(0));
    assert_eq!(marker_index(3, 3), Some(2));
    assert_eq!(marker_index(1, 0), None);
}

fn account_for(book: &Epub) -> Result<&OnlineOrigin, String> {
    book.origin
        .as_ref()
        .filter(|_| !book.offline)
        .ok_or_else(|| "离线阅读仅保存本机进度".into())
}

static MARKER_WRITE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct Neighbour {
    pub id: String,
    pub title: String,
    pub readable: bool,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct ReaderSeries {
    pub uid: String,
    pub offline: bool,
    pub previous: Option<Neighbour>,
    pub next: Option<Neighbour>,
}

fn neighbours(content: &NovelContent, uid: String, offline: bool) -> Option<ReaderSeries> {
    let nav = content.series_navigation.as_ref()?;
    let adjacent = |row: &pixeval_mako::NovelNavigation| {
        (row.id > 0 && row.id != content.id).then(|| Neighbour {
            id: row.id.to_string(),
            title: if row.title.trim().is_empty() {
                format!("小说 {}", row.id)
            } else {
                row.title.clone()
            },
            readable: row.viewable,
            reason: row.viewable_message.clone().unwrap_or_default(),
        })
    };
    let previous = nav.prev_novel.as_ref().and_then(adjacent);
    let next = nav.next_novel.as_ref().and_then(adjacent);
    (previous.is_some() || next.is_some()).then_some(ReaderSeries {
        uid,
        offline,
        previous,
        next,
    })
}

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
                    let series = neighbours(&content, uid.clone(), offline);
                    let server_page = content.marker.map(|m|m.page);
                    let mut opened = book(content, Path::new(&directory), offline)?;
                    opened.origin = Some(OnlineOrigin{uid, work:id, marker:server_page.and_then(|p|marker_index(p,opened.pages.len()))});
                    if let Some(cached) = cached { cache.put(key, cached).map_err(|e|e.to_string())?; }
                    Ok::<_,String>((opened, series))
                }).await.map_err(|e|e.to_string())?
            } => result
        };
        if revision != epoch() || cancel.has_changed().unwrap_or(true) {
            return Ok(None);
        }
        let (book, series) = result?;
        let mut info = novel::select(book);
        info.series = series;
        Ok(Some(info))
    }

    /// Releases a pending fetch when the originating detail page closes.
    pub fn cancel(_cx: &mut ModuleCx) {
        global::<Opening>()
            .get_untracked()
            .0
            .send_modify(|v| *v = v.wrapping_add(1));
    }

    /// Looks up a cloud page if the structured novel response did not include one.
    pub async fn lookup_marker(identity: String) -> Result<Option<u32>, String> {
        let book = novel::opened(&identity)?;
        let origin = account_for(&book)?;
        let auth = AccountRequest::start(&origin.uid).await?;
        let markers = auth.complete(auth.client.get_novel_markers()).await?;
        Ok(markers
            .marked_novels
            .iter()
            .find(|m| m.novel.id == origin.work)
            .and_then(|m| marker_index(m.novel_marker.page, book.pages.len())))
    }

    /// Sends one-based Pixiv progress only for the active account and reader.
    pub async fn set_marker(identity: String, page: u32) -> Result<(), String> {
        let book = novel::opened(&identity)?;
        let origin = account_for(&book)?;
        if page as usize >= book.pages.len() {
            return Err("无效的阅读页码".into());
        }
        let server_page = i32::try_from(page)
            .ok()
            .and_then(|n| n.checked_add(1))
            .ok_or("无效的阅读页码")?;
        let auth = AccountRequest::start(&origin.uid).await?;
        let _guard = MARKER_WRITE.lock().await;
        if !std::sync::Arc::ptr_eq(&book, &novel::opened(&identity)?) {
            return Err("小说已切换".into());
        }
        auth.complete(auth.client.add_novel_marker(origin.work, server_page))
            .await?;
        Ok(())
    }
}

#[test]
fn cached_series_links_keep_exact_ids_direction_and_access_restrictions() {
    let content:NovelContent=serde_json::from_value(serde_json::json!({
        "id":42,"seriesNavigation":{"prevNovel":{"id":"9007199254740993","title":"上一篇","viewable":true},
        "nextNovel":{"id":44,"title":"限制篇","viewable":false,"viewableMessage":"当前账号不可见"}}
    })).unwrap();
    let restored: NovelContent =
        serde_json::from_slice(&serde_json::to_vec(&content).unwrap()).unwrap();
    let links = neighbours(&restored, "31".into(), true).unwrap();
    assert!(links.offline);
    assert_eq!(links.previous.unwrap().id, "9007199254740993");
    let restricted = links.next.unwrap();
    assert!(!restricted.readable);
    assert_eq!(restricted.reason, "当前账号不可见");
    let mut self_link = content;
    self_link
        .series_navigation
        .as_mut()
        .unwrap()
        .prev_novel
        .as_mut()
        .unwrap()
        .id = 42;
    self_link.series_navigation.as_mut().unwrap().next_novel = None;
    assert!(neighbours(&self_link, "31".into(), false).is_none());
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
    let png = png.into_inner();
    runtime.cache().put(source(42), png.clone()).unwrap();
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
    let shared = dir.path().join("shared");
    assert!(offline.export_file("epub", &shared, &runtime).is_err());
    assert!(offline.export_file("html", &shared, &runtime).is_err());
    assert!(offline.export_file("txt", &shared, &runtime).is_ok());
    runtime.cache().put(source(43), png.clone()).unwrap();
    let path = offline.export_file("epub", &shared, &runtime).unwrap();
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    for name in offline.online_images.keys() {
        let mut extracted = Vec::new();
        std::io::Read::read_to_end(&mut archive.by_name(name).unwrap(), &mut extracted).unwrap();
        assert_eq!(extracted, png);
    }
    assert!(
        runtime
            .downloads()
            .current_page_snapshot()
            .ordinary_items
            .is_empty()
    );
}
