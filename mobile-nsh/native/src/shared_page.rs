use crate::archive::Comic;
use image::ImageFormat;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

// A receiver can open the URI after the chooser returns or the reader closes.
// Reuse the same path for a page and retire inactive books on later exports.
const RETENTION: Duration = Duration::from_secs(7 * 24 * 60 * 60);

pub fn prepare(book: &Comic, page: u32, root: &Path) -> Result<String, String> {
    let bytes = book.read_page(page)?;
    prepare_bytes(&book.digest, page, root, &bytes)
}

pub(super) fn prepare_bytes(
    digest: &str,
    page: u32,
    root: &Path,
    bytes: &[u8],
) -> Result<String, String> {
    let extension = match image::guess_format(bytes) {
        Ok(ImageFormat::Jpeg) => "jpg",
        Ok(ImageFormat::Png) => "png",
        Ok(ImageFormat::WebP) => "webp",
        _ => return Err("无法识别此页的图像格式".into()),
    };
    publish(
        root,
        digest,
        &format!("第{:04}页.{extension}", page + 1),
        bytes,
    )
}

pub(super) fn publish(
    root: &Path,
    digest: &str,
    filename: &str,
    bytes: &[u8],
) -> Result<String, String> {
    let directory = root.join(digest);
    fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let path = directory.join(filename);
    let mut temporary = tempfile::NamedTempFile::new_in(&directory).map_err(|e| e.to_string())?;
    temporary.write_all(bytes).map_err(|e| e.to_string())?;
    temporary.persist(&path).map_err(|e| e.to_string())?;

    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(candidate) = name.to_str() else {
                continue;
            };
            if candidate == digest
                || candidate.len() != 64
                || !candidate.bytes().all(|c| c.is_ascii_hexdigit())
            {
                continue;
            }
            if entry.file_type().is_ok_and(|kind| kind.is_dir())
                && entry
                    .metadata()
                    .and_then(|meta| meta.modified())
                    .ok()
                    .and_then(|stamp| stamp.elapsed().ok())
                    .is_some_and(|age| age >= RETENTION)
            {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
    // The host compares fs.read grants with ordinary absolute paths, including
    // on Windows where MobileDirectories itself uses verbatim paths.
    nsh_core::access::canonicalize(&path)
        .map(|file| file.to_string_lossy().into_owned())
        .map_err(|e| e.to_string())
}
