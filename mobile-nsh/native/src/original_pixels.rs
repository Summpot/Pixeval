use crate::accounts::{edit_profile, epoch, share_root};
use image::{GenericImageView, RgbaImage};
use nsh_core::prelude::*;
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

const EDGE: u32 = 512;
static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Default)]
struct Selection(u64, Option<Arc<RgbaImage>>);

pub(super) fn clear() {
    global::<Selection>().set(Selection::default());
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct PixelInfo {
    pub key: String,
    pub width: u32,
    pub height: u32,
    pub tile_size: u32,
}

/// Holds the current reader's bounded original while the viewport requests visible tiles.
#[module]
pub struct OriginalPixels;

#[module]
impl OriginalPixels {
    /// Decodes one verified original off the UI thread, under the same reader limits as the overview.
    pub async fn open(path: String) -> Result<PixelInfo, String> {
        let owner = epoch();
        let key = NEXT.fetch_add(1, Ordering::Relaxed);
        let shared = share_root()?;
        global::<Selection>().set(Selection(key, None));
        let bytes = edit_profile(owner, move |rt| {
            crate::document_export::original_image(
                Path::new(&path),
                Path::new(&rt.directories().downloads),
                &shared,
            )
        })
        .await?;
        let _slot = crate::DECODERS.acquire().await.map_err(|e| e.to_string())?;
        let source = blocking(move || {
            crate::archive::decode_page(&bytes).map(|im| Arc::new(im.into_rgba8()))
        })
        .await
        .map_err(|e| e.to_string())??;
        if epoch() != owner || global::<Selection>().get_untracked().0 != key {
            return Err("阅读画面已切换".into());
        }
        let info = PixelInfo {
            key: key.to_string(),
            width: source.width(),
            height: source.height(),
            tile_size: EDGE,
        };
        global::<Selection>().set(Selection(key, Some(source)));
        Ok(info)
    }
    /// Frees only the matching reader's original when it returns to fit mode or leaves the page.
    pub async fn close(key: String) {
        if key.parse::<u64>().ok() == Some(global::<Selection>().get_untracked().0) {
            clear();
        }
    }
}

#[derive(Clone, Debug, PartialEq, Props)]
pub struct PixelTileProps {
    /// Original image selected by this reader.
    pub source_key: Prop<String>,
    /// Zero-based horizontal tile index.
    pub column: Prop<u32>,
    /// Zero-based vertical tile index.
    pub row: Prop<u32>,
}

/// Displays one original-resolution tile without transferring pixel buffers through JS.
#[component]
pub fn PixelTile(props: PixelTileProps) -> impl IntoElement {
    let tile = resource(
        move || {
            let Selection(key, source) = global::<Selection>().get();
            if props.source_key.get().parse::<u64>().ok() != Some(key) {
                return None;
            }
            Some((source?, props.column.get(), props.row.get()))
        },
        |(source, column, row), _| async move {
            blocking(move || {
                let x = column.saturating_mul(EDGE);
                let y = row.saturating_mul(EDGE);
                let w = source.width().saturating_sub(x).min(EDGE);
                let h = source.height().saturating_sub(y).min(EDGE);
                if w == 0 || h == 0 {
                    return Err("图块越界".to_string());
                }
                let pixels = source.view(x, y, w, h).to_image();
                crate::raster_source(w, h, &pixels)
            })
            .await
            .map_err(|e| e.to_string())?
        },
    );
    dynamic(move || match tile.get() {
        Some(src) => image(src)
            .object_fit(ResizeMode::Stretch)
            .w_full()
            .h_full()
            .into_element(),
        None => view().into_element(),
    })
}
