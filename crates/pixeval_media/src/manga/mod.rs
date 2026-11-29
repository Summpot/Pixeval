// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::CompressionMethod;

use crate::error::MediaError;

#[boltffi::data]
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum MangaArchiveFormat {
    Zip,
    Cbz,
}

/// Pack multiple manga/illustration pages into a CBZ or ZIP archive.
pub fn pack_manga(
    file_paths: Vec<String>,
    output_path: &str,
    format: MangaArchiveFormat,
) -> Result<(), MediaError> {
    pack_manga_with_overwrite(file_paths, output_path, format, true)
}

pub fn pack_manga_with_overwrite(
    file_paths: Vec<String>,
    output_path: &str,
    _format: MangaArchiveFormat,
    overwrite: bool,
) -> Result<(), MediaError> {
    if file_paths.is_empty() {
        return Err(MediaError::InvalidInput {
            message: "No pages to pack".into(),
        });
    }

    let output = Path::new(output_path);
    let parent = output.parent().filter(|path| !path.as_os_str().is_empty()).unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    let writer = BufWriter::new(temp.as_file_mut());
    let mut zip = zip::ZipWriter::new(writer);

    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated);

    for (index, file_path) in file_paths.iter().enumerate() {
        let path = Path::new(file_path);
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("jpg");
        let entry_name = format!("{index:04}.{ext}");

        let mut input = File::open(path).map_err(|e| MediaError::Io {
            message: format!("Failed to read page {file_path}: {e}"),
        })?;

        zip.start_file(entry_name, options)?;
        std::io::copy(&mut input, &mut zip)?;
    }

    zip.finish()?.flush()?;
    if overwrite {
        temp.persist(output).map_err(|err| err.error)?;
    } else if let Err(err) = temp.persist_noclobber(output) {
        if err.error.kind() != std::io::ErrorKind::AlreadyExists || !output.is_file() {
            return Err(err.error.into());
        }
    }

    Ok(())
}
