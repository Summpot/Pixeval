use crate::archive::{MAX_PIXELS, decode_page};
use image::{DynamicImage, ImageDecoder, ImageFormat};
use jpeg_decoder::{Decoder, PixelFormat};
use pixeval_cache::ImageCache;
use std::io::Cursor;

const EDGE: u16 = 256;
pub(crate) const DETAIL_EDGE: u16 = 1280;

pub fn load(
    cache: &ImageCache,
    page_key: &str,
    original: impl FnOnce() -> Result<Vec<u8>, String>,
) -> Result<Vec<u8>, String> {
    load_at(cache, page_key, EDGE, original)
}

pub(crate) fn load_at(
    cache: &ImageCache,
    page_key: &str,
    edge: u16,
    original: impl FnOnce() -> Result<Vec<u8>, String>,
) -> Result<Vec<u8>, String> {
    let key = format!("{page_key}:thumb:{edge}:png:v1");
    if let Some(bytes) = cache.get(key.clone())
        && valid_cached_png(&bytes, edge)
    {
        return Ok(bytes);
    }

    let png = preview_png(&original()?, edge)?;
    cache.put(key, png.clone()).map_err(|e| e.to_string())?;
    Ok(png)
}

pub(crate) fn preview_png(bytes: &[u8], edge: u16) -> Result<Vec<u8>, String> {
    let page = if bytes.starts_with(&[0xff, 0xd8]) {
        scaled_jpeg(bytes, edge)?
    } else {
        decode_page(bytes)?
    };
    let edge = u32::from(edge);
    let preview = if page.width().max(page.height()) > edge {
        page.thumbnail(edge, edge)
    } else {
        page
    };
    let image = preview.into_rgba8();
    let mut encoded = Cursor::new(Vec::new());
    image
        .write_to(&mut encoded, ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(encoded.into_inner())
}

fn valid_cached_png(bytes: &[u8], edge: u16) -> bool {
    let Ok(decoder) = image::codecs::png::PngDecoder::new(Cursor::new(bytes)) else {
        return false;
    };
    let (width, height) = decoder.dimensions();
    if width.max(height) > u32::from(edge) {
        return false;
    }
    DynamicImage::from_decoder(decoder).is_ok()
}

fn scaled_jpeg(bytes: &[u8], edge: u16) -> Result<DynamicImage, String> {
    let mut decoder = Decoder::new(bytes);
    // Use the normal reader for JPEG encodings unsupported by this decoder.
    if decoder.read_info().is_err() {
        return decode_page(bytes);
    }
    let info = decoder.info().ok_or("无法读取 JPEG 尺寸")?;
    if u64::from(info.width) * u64::from(info.height) > MAX_PIXELS {
        return Err("页面超出当前阅读器的图像尺寸限制".into());
    }
    if !matches!(info.pixel_format, PixelFormat::RGB24 | PixelFormat::L8) {
        return decode_page(bytes);
    }
    // Reduce the IDCT output before allocating the color image.
    let (width, height) = decoder.scale(edge, edge).map_err(|e| e.to_string())?;
    let pixels = match decoder.decode() {
        Ok(pixels) => pixels,
        Err(_) => return decode_page(bytes),
    };
    let (w, h) = (u32::from(width), u32::from(height));
    match info.pixel_format {
        PixelFormat::L8 => image::GrayImage::from_raw(w, h, pixels).map(DynamicImage::ImageLuma8),
        _ => image::RgbImage::from_raw(w, h, pixels).map(DynamicImage::ImageRgb8),
    }
    .ok_or_else(|| "无法读取 JPEG 像素".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jpeg_gallery_decodes_at_reduced_resolution_and_keeps_color() {
        let source = image::RgbImage::from_pixel(2048, 1024, image::Rgb([210, 30, 55]));
        let mut jpeg = Cursor::new(Vec::new());
        source.write_to(&mut jpeg, ImageFormat::Jpeg).unwrap();
        let reduced = scaled_jpeg(jpeg.get_ref(), EDGE).unwrap().into_rgb8();
        assert_eq!(reduced.dimensions(), (256, 128));
        let [r, g, b] = reduced.get_pixel(128, 64).0;
        assert!(r.abs_diff(210) < 4 && g.abs_diff(30) < 4 && b.abs_diff(55) < 4);
        assert_eq!(decode_page(jpeg.get_ref()).unwrap().width(), 2048);
    }

    #[test]
    fn detail_and_grid_have_separate_bounded_cached_images() {
        let directory = tempfile::tempdir().unwrap();
        let cache = ImageCache::new(directory.path().display().to_string(), None).unwrap();
        let source = image::RgbImage::from_pixel(1600, 800, image::Rgb([21, 64, 120]));
        let mut jpeg = Cursor::new(Vec::new());
        source.write_to(&mut jpeg, ImageFormat::Jpeg).unwrap();
        for (edge, dimensions) in [(EDGE, (256, 128)), (DETAIL_EDGE, (1280, 640))] {
            let png = load_at(&cache, "cover", edge, || Ok(jpeg.get_ref().clone())).unwrap();
            let image = image::load_from_memory(&png).unwrap().into_rgb8();
            assert_eq!(image.dimensions(), dimensions);
            assert_eq!(
                load_at(&cache, "cover", edge, || panic!("cached cover missing")).unwrap(),
                png
            );
        }
    }

    #[test]
    fn cached_thumbnail_survives_reopen_and_rebuilds_invalid_data() {
        let directory = tempfile::tempdir().unwrap();
        let open = || {
            ImageCache::new(
                directory.path().display().to_string(),
                Some(64 * 1024 * 1024),
            )
            .unwrap()
        };
        let cache = open();
        let source = image::RgbaImage::from_pixel(512, 96, image::Rgba([25, 114, 190, 64]));
        let mut png = Cursor::new(Vec::new());
        source.write_to(&mut png, ImageFormat::Png).unwrap();
        let cold = load(&cache, "page", || Ok(png.get_ref().clone())).unwrap();
        let pixels = image::load_from_memory(&cold).unwrap().into_rgba8();
        assert_eq!(pixels.dimensions(), (256, 48));
        assert_eq!(pixels.get_pixel(10, 10).0, [25, 114, 190, 64]);
        cache.close();
        drop(cache);

        let cache = open();
        assert_eq!(
            load(&cache, "page", || panic!("warm hit read the original")).unwrap(),
            cold
        );
        let key = format!("page:thumb:{EDGE}:png:v1");
        for invalid in [vec![0], png.get_ref().clone()] {
            cache.put(key.clone(), invalid).unwrap();
            assert_eq!(
                load(&cache, "page", || Ok(png.get_ref().clone())).unwrap(),
                cold
            );
            assert_eq!(
                load(&cache, "page", || panic!("cache was not repaired")).unwrap(),
                cold
            );
        }
    }
}
