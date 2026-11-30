use crate::{
    OpenBook,
    accounts::{epoch, profile::AccountRequest},
    archive::Comic,
    discovery::preview_url,
    ugoira::{self, AnimationInfo},
};
use nsh_core::prelude::*;
use pixeval_mako::{Illustration, ImageUrls};
use sha2::{Digest, Sha256};
use std::sync::Arc;

pub(super) enum ReaderBook {
    Archive(Comic),
    Pixiv(PixivArt),
}
impl ReaderBook {
    pub(super) fn ratios(&self) -> Result<Vec<f64>, String> {
        match self {
            Self::Archive(b) => b.page_ratios(),
            Self::Pixiv(b) => b
                .ratios
                .lock()
                .map(|r| r.clone())
                .map_err(|_| "图像尺寸读取中断".into()),
        }
    }
}

struct PageUrls {
    preview: Option<String>,
    original: Option<String>,
}
pub(super) struct PixivArt {
    pages: Vec<PageUrls>,
    ratios: std::sync::Mutex<Vec<f64>>,
    pub(super) digest: String,
}
impl PixivArt {
    fn new(i: &Illustration) -> Result<Self, String> {
        if i.illust_type.is_ugoira() {
            return Err("此作品是 Ugoira 动图".into());
        }
        let urls = |u: &ImageUrls, original: Option<&String>| {
            let original = [original, u.original.as_ref()]
                .into_iter()
                .flatten()
                .find(|s| preview_url(s))
                .cloned();
            let preview = [
                u.medium.as_ref(),
                u.large.as_ref(),
                u.square_medium.as_ref(),
            ]
            .into_iter()
            .flatten()
            .find(|s| preview_url(s))
            .cloned()
            .or_else(|| original.clone());
            PageUrls { original, preview }
        };
        let pages = if i.meta_pages.is_empty() {
            if i.page_count > 1 {
                return Err("Pixiv 尚未返回完整的漫画页表".into());
            }
            vec![urls(
                &i.image_urls,
                i.meta_single_page.original_image_url.as_ref(),
            )]
        } else {
            if i.page_count > 0 && i.page_count as usize != i.meta_pages.len() {
                return Err("返回的漫画页数与页表不符".into());
            }
            i.meta_pages
                .iter()
                .map(|p| urls(&p.image_urls, None))
                .collect()
        };
        if pages.iter().all(|p| p.preview.is_none()) {
            return Err("此作品没有可读取的图像".into());
        }
        let mut hash = Sha256::new();
        hash.update(i.id.to_le_bytes());
        for p in &pages {
            for url in [&p.preview, &p.original] {
                hash.update(url.as_deref().unwrap_or("").as_bytes());
                hash.update([0]);
            }
        }
        let ratio = if i.width > 0 && i.height > 0 {
            f64::from(i.height) / f64::from(i.width)
        } else {
            1.0
        };
        let ratios = std::sync::Mutex::new(vec![ratio; pages.len()]);
        Ok(Self {
            pages,
            ratios,
            digest: hex::encode(hash.finalize()),
        })
    }
    pub(super) fn url(&self, page: u32, original: bool) -> Result<&str, String> {
        let p = self.pages.get(page as usize).ok_or("页码超出范围")?;
        if original {
            p.original
                .as_deref()
                .ok_or_else(|| "此页没有可用原图".into())
        } else {
            p.preview
                .as_deref()
                .ok_or_else(|| "此页没有可用预览图".into())
        }
    }
    pub(super) fn remember_ratio(&self, page: u32, data: &[u8]) {
        if let Ok(size) = imagesize::blob_size(data) {
            if size.width > 0 && size.height > 0 {
                if let Ok(mut ratios) = self.ratios.lock() {
                    if let Some(ratio) = ratios.get_mut(page as usize) {
                        *ratio = size.height as f64 / size.width as f64;
                    }
                }
            }
        }
    }
}

pub(super) async fn bytes(cache: &pixeval_cache::ImageCache, url: &str) -> Result<Vec<u8>, String> {
    cache
        .get_or_fetch_bounded(
            url.into(),
            "https://www.pixiv.net/".into(),
            crate::archive::MAX_PAGE_BYTES,
        )
        .await
        .map_err(|error| match error {
            pixeval_cache::CacheError::ItemTooLarge { .. } => "此页超过本机单页大小限制".into(),
            _ => "图像读取失败，请检查网络后重试".into(),
        })
}

#[derive(Clone)]
struct Opening(tokio::sync::watch::Sender<u64>);
impl Default for Opening {
    fn default() -> Self {
        Self(tokio::sync::watch::channel(0).0)
    }
}

/// Opens Pixiv illustrations and manga in the paged and continuous readers.
#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct OnlineWork {
    pub title: String,
    pub pages: u32,
    pub animation: Option<AnimationInfo>,
}

/// Opens the reader or animation player for a Pixiv artwork.
#[module]
pub struct OnlineArt;
#[module]
impl OnlineArt {
    /// Reads the ordered page manifest. Pixel requests start when each page becomes visible.
    pub async fn open(uid: String, id: String) -> Result<Option<OnlineWork>, String> {
        open_work(uid, id, false).await
    }

    /// Opens a neighbouring still work without replacing the active book on a type change.
    pub async fn open_pages(uid: String, id: String) -> Result<Option<OnlineWork>, String> {
        open_work(uid, id, true).await
    }
    /// Cancels an unfinished open after leaving the work's details.
    pub fn cancel(_cx: &mut ModuleCx) {
        global::<Opening>()
            .get_untracked()
            .0
            .send_modify(|v| *v = v.wrapping_add(1));
    }
}

async fn open_work(uid: String, id: String, still_only: bool) -> Result<Option<OnlineWork>, String> {
    let signal = global::<Opening>().get_untracked().0;
    signal.send_modify(|v| *v = v.wrapping_add(1));
    let mut cancel = signal.subscribe();
    let revision = epoch();
    let id = id
        .parse::<i64>()
        .ok()
        .filter(|v| *v > 0)
        .ok_or("作品 ID 无效")?;
    let auth = AccountRequest::start(&uid).await?;
    let i = tokio::select! {biased; _=cancel.changed()=>return Ok(None), value=auth.complete(auth.client.get_illustration(id))=>value?};
    if i.id != id {
        return Err("返回的作品 ID 不匹配".into());
    }
    if i.illust_type.is_ugoira() {
        if still_only {
            return Err("此作品现为 Ugoira 动图，请从详情打开".into());
        }
        let mut changes = crate::accounts::observe_epoch();
        let animation = tokio::select! {
            biased;
            _ = cancel.changed() => return Ok(None),
            _ = changes.changed() => return Ok(None),
            result = async {
                let metadata = auth.complete(auth.client.get_ugoira_metadata(id)).await?;
                let (cache, directory) = auth.local(|rt| Ok((rt.cache(), rt.directories().cache))).await?;
                ugoira::fetch_online(metadata, cache, directory).await
            } => result?
        };
        if revision != epoch() || cancel.has_changed().unwrap_or(true) {
            return Ok(None);
        }
        let info = ugoira::select(animation, i.title.clone());
        return Ok(Some(OnlineWork {
            title: i.title,
            pages: 0,
            animation: Some(info),
        }));
    }
    let b = PixivArt::new(&i)?;
    let info = OnlineWork {
        title: i.title,
        pages: b.pages.len() as u32,
        animation: None,
    };
    if revision != epoch() || cancel.has_changed().unwrap_or(true) {
        return Ok(None);
    }
    global::<OpenBook>().set(Some(Arc::new(ReaderBook::Pixiv(b))));
    Ok(Some(info))
}

#[test]
fn ordered_manifest_shares_originals_keeps_missing_pages_and_learns_each_ratio() {
    use pixeval_mako::{MetaPage, MetaSinglePage};
    let page = |n: usize, original: bool| MetaPage {
        image_urls: ImageUrls {
            medium: Some(format!("https://i.pximg.net/s/{n}")),
            original: original.then(|| format!("https://i.pximg.net/o/{n}")),
            ..Default::default()
        },
    };
    let illust = Illustration {
        id: 9007199254740993,
        width: 10,
        height: 20,
        page_count: 2,
        meta_pages: vec![page(1, true), page(2, false)],
        ..Default::default()
    };
    let art = PixivArt::new(&illust).unwrap();
    assert_eq!(art.url(0, true).unwrap(), "https://i.pximg.net/o/1");
    assert_eq!(art.url(1, false).unwrap(), "https://i.pximg.net/s/2");
    assert!(art.url(1, true).is_err() && art.url(2, false).is_err());
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(6, 2)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    art.remember_ratio(1, png.get_ref());
    assert_eq!(*art.ratios.lock().unwrap(), [2.0, 2.0 / 6.0]);
    let dir = tempfile::tempdir().unwrap();
    let file =
        crate::shared_page::prepare_bytes(&art.digest, 1, dir.path(), png.get_ref()).unwrap();
    assert_eq!(std::fs::read(file).unwrap(), *png.get_ref());
    let single = Illustration {
        page_count: 1,
        meta_single_page: MetaSinglePage {
            original_image_url: Some("file:///other".into()),
        },
        ..Default::default()
    };
    assert!(PixivArt::new(&single).is_err());
}
