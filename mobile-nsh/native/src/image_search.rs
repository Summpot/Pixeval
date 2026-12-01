use crate::accounts::{epoch, observe_epoch};
use async_compat::Compat;
use base64::{Engine, engine::general_purpose::STANDARD};
use nsh_core::{
    file_dialog::FileFilter,
    picker::{FilePickRequest, PickedStatus},
    prelude::*,
};
use pixeval_booru::{BooruClient, BooruPlatform};
use pixeval_saucenao::{SauceNaoClient, SauceNaoError, SauceNaoItem};
use std::{path::Path, sync::Arc};

pub(super) const MAX_IMAGE: usize = 16 << 20;
fn take_shared(root: &Path, key: &str) -> Result<Option<Vec<u8>>, String> {
    use std::io::Read;
    if !crate::routes::share_key(key) {
        return Err("无法读取这次图片分享，请重新选择图片".into());
    }
    let file = root.join("pending-image-shares").join(key);
    let claimed = file.with_extension("reading");
    match std::fs::rename(&file, &claimed) {
        Ok(()) => (),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("无法接收分享的图片".into()),
    }
    let result = (|| {
        let input = std::fs::File::open(&claimed).map_err(|_| "无法读取分享的图片")?;
        let mut bytes = Vec::new();
        input
            .take(MAX_IMAGE as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "无法读取分享的图片")?;
        if bytes.len() > MAX_IMAGE {
            return Err("分享的图片超过 16 MiB".into());
        }
        Ok(Some(bytes))
    })();
    std::fs::remove_file(claimed).map_err(|_| "无法完成图片交接")?;
    result
}
#[derive(Default, Clone)]
struct Incoming(Option<(u64, String, Arc<Vec<u8>>)>);

#[test]
fn a_shared_image_is_claimed_once_and_only_from_the_inbox() {
    let dir = tempfile::tempdir().unwrap();
    let pending = dir.path().join("pending-image-shares");
    std::fs::create_dir(&pending).unwrap();
    let key = "2b313315-1ee4-4f48-ae9e-8d032ede816d";
    std::fs::write(pending.join(key), b"selected image bytes").unwrap();
    assert!(take_shared(dir.path(), "../elsewhere").is_err());
    assert_eq!(
        take_shared(dir.path(), key).unwrap().unwrap(),
        b"selected image bytes"
    );
    assert!(take_shared(dir.path(), key).unwrap().is_none());
    let big = std::fs::File::create(pending.join(key)).unwrap();
    big.set_len(MAX_IMAGE as u64 + 1).unwrap();
    drop(big);
    assert!(take_shared(dir.path(), key).is_err());
    assert_eq!(std::fs::read_dir(pending).unwrap().count(), 0);
}
#[derive(Default, Clone)]
struct Selection(Option<(u64, Arc<Vec<u8>>)>);
#[derive(Default, Clone)]
struct Resolved(Option<(u64, Arc<pixeval_booru::BooruPost>)>);
#[derive(Clone)]
struct SearchRun(tokio::sync::watch::Sender<u64>);
impl Default for SearchRun {
    fn default() -> Self {
        Self(tokio::sync::watch::channel(0).0)
    }
}

fn decode_clipboard(url: &str) -> Result<Vec<u8>, String> {
    let (header, data) = url.split_once(',').ok_or("剪贴板没有可读取的图片")?;
    if !matches!(
        header,
        "data:image/png;base64" | "data:image/jpeg;base64" | "data:image/webp;base64"
    ) || data.len() > MAX_IMAGE.div_ceil(3) * 4
    {
        return Err("剪贴板图片格式或大小不受支持".into());
    }
    STANDARD.decode(data).map_err(|_| "剪贴板图片损坏".into())
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct SelectedImage {
    pub name: String,
    pub thumbnail: String,
}

async fn select(owner: u64, active: tokio::sync::watch::Receiver<u64>, bytes: Vec<u8>, name: String) -> Result<SelectedImage, String> {
    if owner != epoch() {
        return Err("资料已切换".into());
    }
    if bytes.len() > MAX_IMAGE {
        return Err("图片超过 16 MiB".into());
    }
    if !matches!(
        image::guess_format(&bytes),
        Ok(image::ImageFormat::Jpeg | image::ImageFormat::Png | image::ImageFormat::WebP)
    ) {
        return Err("请选择 JPEG、PNG 或 WebP 图片".into());
    }
    let (bytes, thumbnail) = blocking(move || {
        let png = crate::thumbnail::preview_png(&bytes, 192)?;
        let mut uri = String::from("data:image/png;base64,");
        STANDARD.encode_string(png, &mut uri);
        Ok::<_, String>((bytes, uri))
    }).await.map_err(|e| e.to_string())??;
    if owner != epoch() || active.has_changed().unwrap_or(true) {
        return Err("imageSearch.Cancelled".into());
    }
    global::<Selection>().set(Selection(Some((owner, Arc::new(bytes)))));
    global::<Resolved>().set(Resolved(None));
    Ok(SelectedImage { name, thumbnail })
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct MatchCard {
    pub title: String,
    pub author: String,
    pub similarity: String,
    pub platform: String,
    pub id: Option<String>,
}
fn card(item: SauceNaoItem) -> MatchCard {
    let id = item.artwork_id.filter(|id| valid_id(&item.platform, id));
    MatchCard {
        title: item.title,
        author: item.author_name,
        similarity: format!("{:.2}%", item.similarity),
        platform: item.platform,
        id,
    }
}
fn valid_id(platform: &str, id: &str) -> bool {
    if platform == "sankaku" {
        return !id.is_empty()
            && id.len() <= 64
            && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    }
    (platform == "pixiv" || BooruPlatform::from_str_name(platform).is_some())
        && !id.is_empty()
        && id.bytes().all(|b| b.is_ascii_digit())
        && id.parse::<u64>().is_ok_and(|v| v > 0)
}
fn search_error(error: SauceNaoError) -> String {
    match error {
        SauceNaoError::InvalidApiKey => "imageSearch.InvalidKey".into(),
        SauceNaoError::RateLimited { wait_seconds } => {
            format!("imageSearch.Quota:{wait_seconds}")
        }
        SauceNaoError::ParseError { .. } => "imageSearch.BadResponse".into(),
        SauceNaoError::NetworkError { .. } => "imageSearch.Network".into(),
        SauceNaoError::ApiError { status, .. } => format!("imageSearch.Service:{status}"),
    }
}
#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct SourcePost {
    pub id: String,
    pub author: String,
    pub tags: Vec<SourceTag>,
    pub original: Option<String>,
    pub restricted: bool,
}
#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct SourceTag {
    pub category: String,
    pub name: String,
}

/// Selects a local image and submits it only when a user requests a SauceNAO search.
#[module]
pub struct ImageSearch;

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct SearchKeyStatus {
    pub profile: String,
    pub supported: bool,
    pub saved: bool,
}

#[module]
impl ImageSearch {
    /// Reports whether this profile has a key without returning the key to the UI.
    pub async fn key_status() -> Result<SearchKeyStatus, String> {
        let owner = epoch();
        crate::runtime().await?;
        let supported = cfg!(any(target_os = "android", target_os = "ios"));
        let saved = supported && crate::accounts::sauce_key(owner).await?.is_some();
        Ok(SearchKeyStatus { profile: owner.to_string(), supported, saved })
    }

    /// Stores or removes a SauceNAO key only after the user chooses that action.
    pub async fn set_key(profile: String, value: Option<String>) -> Result<(), String> {
        let owner = profile.parse().map_err(|_| "资料无效")?;
        if value.as_ref().is_some_and(|key|
            key.is_empty() || key.len() > 4096 || key.chars().any(char::is_control)
        ) {
            return Err("imageSearch.InvalidKey".into());
        }
        crate::accounts::set_sauce_key(owner, value).await
    }
    /// Claims the opaque handoff once before the router opens a page.
    pub async fn receive(key: String) -> Result<bool, String> {
        crate::runtime().await?;
        let owner = epoch();
        let root = crate::routes::share_root().ok_or("无法访问分享目录")?;
        let name = key.clone();
        let bytes = blocking(move || take_shared(&root, &name))
            .await
            .map_err(|e| e.to_string())??;
        let Some(bytes) = bytes else { return Ok(false) };
        if owner != epoch() {
            return Ok(false);
        }
        global::<Incoming>().set(Incoming(Some((owner, key, Arc::new(bytes)))));
        Ok(true)
    }
    /// Selects the pending image. Upload still requires a separate search action.
    pub async fn shared(key: String) -> Result<SelectedImage, String> {
        let active = global::<SearchRun>().get_untracked().0.subscribe();
        let incoming = global::<Incoming>();
        let (owner, received, bytes) = incoming.get_untracked().0.ok_or("分享的图片已使用")?;
        if received != key {
            return Err("分享的图片已更换".into());
        }
        incoming.set(Incoming(None));
        select(owner, active, Arc::unwrap_or_clone(bytes), "系统分享的图片".into()).await
    }
    /// Select an image with the system picker without uploading it.
    pub async fn pick() -> Result<Option<SelectedImage>, String> {
        let owner = epoch();
        let active = global::<SearchRun>().get_untracked().0.subscribe();
        let request = FilePickRequest::default()
            .max_size(MAX_IMAGE as u64)
            .filter(FileFilter::new("图片", ["jpg", "jpeg", "png", "webp"]));
        let Some(file) = pick_files(request).await.into_iter().next() else {
            return Ok(None);
        };
        if active.has_changed().unwrap_or(true) {
            return Ok(None);
        }
        if file.status != PickedStatus::Read {
            return Err("无法读取图片或图片超过 16 MiB".into());
        }
        select(owner, active, file.data.bytes().to_vec(), file.name).await.map(Some)
    }
    /// Accepts only encoded clipboard image data returned by the system clipboard.
    pub async fn pasted(url: String) -> Result<SelectedImage, String> {
        let owner = epoch();
        let active = global::<SearchRun>().get_untracked().0.subscribe();
        let bytes = blocking(move || decode_clipboard(&url)).await.map_err(|e| e.to_string())??;
        select(owner, active, bytes, "剪贴板图片".into()).await
    }
    /// Reads the host clipboard without sending the original image through JavaScript.
    pub async fn paste_clipboard(sys: System) -> Result<SelectedImage, String> {
        if !sys.access.allows_clipboard() {
            return Err("未获剪贴板访问权限".into());
        }
        let owner = epoch();
        let active = global::<SearchRun>().get_untracked().0.subscribe();
        // NSH's metadata probe acquires ClipboardManager on the Android UI
        // thread. API 26 constructs a Handler on its first acquisition; doing
        // that in the image I/O worker crashes a freshly started activity.
        // Some providers advertise only a URI, so still inspect its MIME type.
        #[cfg(target_os = "android")]
        let _ = clipboard_has_image().await;
        if active.has_changed().unwrap_or(true) || owner != epoch() {
            return Err("操作已取消".into());
        }
        let image = clipboard_image().await.ok_or("imageSearch.UnreadableClip")?;
        if active.has_changed().unwrap_or(true) {
            return Err("操作已取消".into());
        }
        let bytes = blocking(move || decode_clipboard(&image.url)).await.map_err(|e| e.to_string())??;
        select(owner, active, bytes, "剪贴板图片".into()).await
    }
    /// Compatibility entry point for earlier Android clients.
    pub async fn paste_android(sys: System) -> Result<SelectedImage, String> {
        Self::paste_clipboard(sys).await
    }
    /// Selects a finished original inside the current profile's private library.
    pub async fn artwork(file: String) -> Result<SelectedImage, String> {
        let owner = epoch();
        let active = global::<SearchRun>().get_untracked().0.subscribe();
        let root = crate::runtime().await?.directories().downloads;
        let (data, name) = blocking(move || {
            use std::io::Read;
            let path =
                crate::artwork::image_path(Path::new(&root), Path::new(&file), "作品原图不存在")?;
            let name = path
                .file_name()
                .ok_or("文件名无效")?
                .to_string_lossy()
                .into_owned();
            let mut data = Vec::new();
            std::fs::File::open(path)
                .and_then(|f| f.take(MAX_IMAGE as u64 + 1).read_to_end(&mut data))
                .map_err(|_| "无法读取作品原图")?;
            Ok::<_, String>((data, name))
        })
        .await
        .map_err(|e| e.to_string())??;
        if active.has_changed().unwrap_or(true) {
            return Err("已取消".into());
        }
        select(owner, active, data, name).await
    }
    /// Sends one request. A retry must originate from the search button.
    pub async fn search(key: String) -> Result<Vec<MatchCard>, String> {
        let (owner, image) = global::<Selection>()
            .get_untracked()
            .0
            .ok_or("请先选择图片")?;
        let signal = global::<SearchRun>().get_untracked().0;
        signal.send_modify(|v| *v = v.wrapping_add(1));
        let mut cancel = signal.subscribe();
        let mut profile = observe_epoch();
        let prefs = crate::runtime().await?.preferences();
        if owner != epoch() {
            return Err("资料已切换".into());
        }
        let key = if key.trim().is_empty() {
            crate::accounts::sauce_key(owner).await?.ok_or("imageSearch.MissingKey")?
        } else {
            key
        };
        let client = SauceNaoClient::new(key, prefs.request_proxy());
        tokio::select! {biased;_=cancel.changed()=>Err("已取消检索".into()),_=profile.changed()=>Err("资料已切换".into()),
        result=Compat::new(client.search_once(image.as_ref().clone()))=>result.map(|items|items.into_iter().map(card).collect()).map_err(search_error)}
    }
    /// Reads the result's source post using the same Booru parser as the desktop app.
    pub async fn source(platform: String, id: String) -> Result<SourcePost, String> {
        if !valid_id(&platform, &id) {
            return Err("无效的来源作品 ID".into());
        }
        let site = BooruPlatform::from_str_name(&platform).ok_or("无法解析此来源站")?;
        let owner = epoch();
        let mut changes = observe_epoch();
        let mut cancel = global::<SearchRun>().get_untracked().0.subscribe();
        let client = BooruClient::new(crate::runtime().await?.preferences().request_proxy());
        let post = tokio::select! {biased;_=cancel.changed()=>return Err("已取消".into()),_=changes.changed()=>return Err("资料已切换".into()),
        result=Compat::new(client.get_post(site,id.clone()))=>result.map_err(|_|"imageSearch.Unavailable")?};
        if owner != epoch() || post.id != id || post.platform != site {
            return Err("来源站返回了不同的作品".into());
        }
        let restricted = post.is_banned || post.is_deleted;
        global::<Resolved>().set(Resolved(Some((owner, Arc::new(post.clone())))));
        let original =
            (!restricted && post.original_url.starts_with("https://")).then_some(post.original_url);
        Ok(SourcePost {
            id,
            author: post.uploader_name,
            original,
            restricted,
            tags: post
                .tags
                .into_iter()
                .map(|t| SourceTag { category: t.tag_type, name: t.name })
                .collect(),
        })
    }
    /// Enqueues the displayed original with the profile's ordinary download settings.
    pub async fn download(platform: String, id: String) -> Result<bool, String> {
        let (owner, post) = global::<Resolved>()
            .get_untracked()
            .0
            .ok_or("请先打开来源作品")?;
        if post.platform.as_str() != platform || post.id != id {
            return Err("来源作品已变化".into());
        }
        crate::accounts::edit_profile(owner, move |rt| {
            let _preparing = crate::download_service::prepare(rt, true)?;
            rt.downloads().enqueue_mobile_booru(
                (*post).clone(),
                rt.preferences().download_path_macro,
                rt.directories().downloads,
            )
        })
        .await
    }
    /// Stops outstanding requests and clears private data when the page closes.
    pub fn cancel(clear: bool, _cx: &mut ModuleCx) {
        global::<SearchRun>()
            .get_untracked()
            .0
            .send_modify(|v| *v = v.wrapping_add(1));
        if clear {
            global::<Selection>().set(Selection(None));
            global::<Resolved>().set(Resolved(None));
        }
    }
}
