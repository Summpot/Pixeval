use image::{DynamicImage, ImageReader};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use zip::ZipArchive;

pub const MAX_ARCHIVE_BYTES: u64 = 64 * 1024 * 1024;
pub(super) const MAX_PAGE_BYTES: u64 = 24 * 1024 * 1024;
pub(crate) const MAX_PIXELS: u64 = 24_000_000;

pub struct Comic {
    archive: Mutex<ZipArchive<File>>,
    pages: Vec<usize>,
    ratios: OnceLock<Result<Vec<f64>, String>>,
    pub digest: String,
}

impl Comic {
    pub fn open(bytes: &[u8], cache_directory: &Path) -> Result<Self, String> {
        Self::from_archive(
            open_archive(bytes, cache_directory)?,
            hex::encode(Sha256::digest(bytes)),
        )
    }

    pub fn from_archive(mut archive: ZipArchive<File>, digest: String) -> Result<Self, String> {
        let mut pages = Vec::new();
        for index in 0..archive.len() {
            let entry = archive.by_index_raw(index).map_err(|e| e.to_string())?;
            let name = entry.name();
            if entry.is_file()
                && !name
                    .split('/')
                    .any(|part| part.starts_with('.') || part == "__MACOSX")
                && matches!(
                    name.rsplit('.')
                        .next()
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .as_str(),
                    "jpg" | "jpeg" | "png" | "webp"
                )
            {
                pages.push((name.to_owned(), index));
            }
        }
        if pages.is_empty() {
            return Err("文件中没有可阅读的 JPEG、PNG 或 WebP 页面".into());
        }
        pages.sort_by(|(a, _), (b, _)| a.cmp(b));
        Ok(Self {
            archive: Mutex::new(archive),
            pages: pages.into_iter().map(|(_, index)| index).collect(),
            ratios: OnceLock::new(),
            digest,
        })
    }

    pub fn page_count(&self) -> u32 {
        self.pages.len() as u32
    }

    pub fn page_ratios(&self) -> Result<Vec<f64>, String> {
        self.ratios.get_or_init(|| self.measure_pages()).clone()
    }

    fn measure_pages(&self) -> Result<Vec<f64>, String> {
        let mut ratios = Vec::with_capacity(self.pages.len());
        let mut header = Vec::new();
        for &index in &self.pages {
            let mut archive = self.archive.lock().map_err(|_| "文件读取已中断")?;
            let ratio = archive
                .by_index(index)
                .ok()
                .and_then(|entry| image_ratio(entry, &mut header));
            // Keep the page selectable if its header is damaged or unusually large.
            ratios.push(ratio.unwrap_or(1.0));
        }
        Ok(ratios)
    }

    pub fn read_page(&self, page: u32) -> Result<Vec<u8>, String> {
        let index = *self.pages.get(page as usize).ok_or("页码超出范围")?;
        let mut archive = self.archive.lock().map_err(|_| "文件读取已中断")?;
        let entry = archive.by_index(index).map_err(|e| e.to_string())?;
        read_image(entry)
    }
}

pub(super) fn image_ratio(mut entry: impl Read, header: &mut Vec<u8>) -> Option<f64> {
    header.clear();
    // The first chunk covers PNG, WebP and most JPEGs. Allow larger JPEG
    // metadata without decompressing a whole page just to place its card.
    entry.by_ref().take(512).read_to_end(header).ok()?;
    if let Ok(size) = imagesize::blob_size(header) {
        return (size.width > 0 && size.height > 0).then(|| size.height as f64 / size.width as f64);
    }
    if header.starts_with(&[0xff, 0xd8]) {
        // The SOF can follow several 64 KiB APP segments. Read the JPEG
        // header as a stream so a valid page still occupies its true height.
        let mut decoder =
            jpeg_decoder::Decoder::new(header.as_slice().chain(entry).take(MAX_PAGE_BYTES));
        decoder.read_info().ok()?;
        let info = decoder.info()?;
        return (info.width > 0 && info.height > 0)
            .then(|| f64::from(info.height) / f64::from(info.width));
    }
    entry.take(64 * 1024 - 512).read_to_end(header).ok()?;
    let size = imagesize::blob_size(header).ok()?;
    (size.width > 0 && size.height > 0).then(|| size.height as f64 / size.width as f64)
}

pub(crate) fn read_image(entry: zip::read::ZipFile<'_, File>) -> Result<Vec<u8>, String> {
    let size = entry.size();
    read_image_bytes(entry, size)
}

pub(super) fn read_image_bytes(entry: impl Read, size: u64) -> Result<Vec<u8>, String> {
    if size > MAX_PAGE_BYTES {
        return Err("单页文件超过 24 MiB".into());
    }
    let mut bytes = Vec::new();
    entry
        .take(MAX_PAGE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_PAGE_BYTES {
        return Err("单页文件超过 24 MiB".into());
    }
    Ok(bytes)
}

pub fn open_archive(bytes: &[u8], directory: &Path) -> Result<ZipArchive<File>, String> {
    ZipArchive::new(backing_file(bytes, directory)?).map_err(|_| "无法读取 ZIP / CBZ 文件".to_string())
}

pub(super) fn backing_file(bytes: &[u8], directory: &Path) -> Result<File, String> {
    if bytes.len() as u64 > MAX_ARCHIVE_BYTES {
        return Err("文件超过 64 MiB".into());
    }
    // The picker owns its input. Keep a private, automatically unlinked
    // backing file so reading one page does not retain the ZIP in RAM.
    let mut backing = tempfile::tempfile_in(directory).map_err(|e| e.to_string())?;
    backing.write_all(bytes).map_err(|e| e.to_string())?;
    Ok(backing)
}

pub fn decode_page(bytes: &[u8]) -> Result<DynamicImage, String> {
    decode_image(bytes, MAX_PIXELS)
}

pub(crate) fn decode_image(bytes: &[u8], pixel_limit: u64) -> Result<DynamicImage, String> {
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let decoder = reader
        .into_decoder()
        .map_err(|e| format!("无法读取页面图像：{e}"))?;
    let (w, h) = image::ImageDecoder::dimensions(&decoder);
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > pixel_limit {
        return Err("页面超出当前阅读器的图像尺寸限制".into());
    }
    DynamicImage::from_decoder(decoder).map_err(|e| format!("无法解码页面图像：{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    #[test]
    fn measures_jpeg_after_multiple_large_metadata_segments() {
        let image = image::RgbImage::new(30, 90);
        let mut jpeg = Cursor::new(Vec::new());
        image.write_to(&mut jpeg, image::ImageFormat::Jpeg).unwrap();
        let jpeg = jpeg.into_inner();
        let mut bytes = jpeg[..2].to_vec();
        for _ in 0..2 {
            bytes.extend([0xff, 0xed, 0xff, 0xff]);
            bytes.resize(bytes.len() + 65_533, 0);
        }
        bytes.extend_from_slice(&jpeg[2..]);
        assert_eq!(image_ratio(bytes.as_slice(), &mut Vec::new()), Some(3.0));
    }

    #[test]
    fn indexes_only_visible_images_and_reads_the_requested_page() {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in [
            ("chapter/0002.JPG", b"second".as_slice()),
            ("__MACOSX/0001.png", b"metadata"),
            ("chapter/.preview.png", b"hidden"),
            ("chapter/0001.webp", b"first"),
            ("ComicInfo.xml", b"info"),
        ] {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        let input = zip.finish().unwrap().into_inner();
        let directory = tempfile::tempdir().unwrap();
        let comic = Comic::open(&input, directory.path()).unwrap();
        assert_eq!(comic.page_count(), 2);
        assert_eq!(comic.page_ratios().unwrap(), [1.0, 1.0]);
        assert_eq!(comic.read_page(1).unwrap(), b"second");
        assert_eq!(comic.read_page(0).unwrap(), b"first");
        assert!(comic.read_page(2).is_err());
        assert!(decode_page(&comic.read_page(0).unwrap()).is_err());
    }
}
