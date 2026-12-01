// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

use std::io::{self, Write};
use std::path::Path;
use tempfile::{NamedTempFile, TempPath};

use futures_util::StreamExt;
use pixeval_maho::MahoHttpClient;
use tokio::fs::{self, File};
use tokio::io::AsyncWriteExt;
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

const MAX_RETRIES: u32 = 3;

#[derive(Debug)]
pub enum TransferOutcome {
    Completed { skipped: bool },
    Cancelled,
    Failed(String),
}

pub async fn download_file(
    client: &MahoHttpClient,
    semaphore: &Semaphore,
    token: &CancellationToken,
    url: &str,
    destination: &str,
    overwrite: bool,
    mut on_progress: impl FnMut(f64),
) -> TransferOutcome {
    let permit = match semaphore.acquire().await {
        Ok(permit) => permit,
        Err(_) => return TransferOutcome::Cancelled,
    };

    if token.is_cancelled() {
        drop(permit);
        return TransferOutcome::Cancelled;
    }

    if !url.starts_with("http://") && !url.starts_with("https://") {
        on_progress(100.0);
        return TransferOutcome::Completed { skipped: true };
    }

    if Path::new(destination).exists() && !overwrite {
        on_progress(100.0);
        return TransferOutcome::Completed { skipped: true };
    }

    let temp_dest = format!("{destination}.pixevaldownloading");
    if let Some(parent) = Path::new(&temp_dest).parent() {
        if let Err(err) = fs::create_dir_all(parent).await {
            return TransferOutcome::Failed(format!("Create directory error: {err}"));
        }
    }

    // A transfer owns its slot even while waiting for response headers.
    on_progress(0.0);
    let mut last_error: Option<String> = None;
    for attempt in 1..=MAX_RETRIES {
        if token.is_cancelled() {
            let _ = fs::remove_file(&temp_dest).await;
            return TransferOutcome::Cancelled;
        }
        if attempt > 1 {
            let backoff_ms = 500 * (1 << (attempt - 2));
            tokio::select! {
                _ = tokio::time::sleep(std::time::Duration::from_millis(backoff_ms)) => {}
                _ = token.cancelled() => {
                    let _ = fs::remove_file(&temp_dest).await;
                    return TransferOutcome::Cancelled;
                }
            }
        }

        let _ = fs::remove_file(&temp_dest).await;
        let send_future = client
            .get(url)
            .header("Referer", "https://app-api.pixiv.net/")
            .header(
                "User-Agent",
                "PixivAndroidApp/6.199.0 (Android 15.0; Pixel 8)",
            )
            .send();
        let response = tokio::select! {
            result = send_future => result,
            _ = token.cancelled() => {
                let _ = fs::remove_file(&temp_dest).await;
                return TransferOutcome::Cancelled;
            }
        };

        let response = match response {
            Ok(response) if response.status().is_success() => response,
            Ok(response) => {
                let status = response.status();
                let message = format!("HTTP error: {status}");
                if status == http::StatusCode::NOT_FOUND || status.is_client_error() {
                    let _ = fs::remove_file(&temp_dest).await;
                    return TransferOutcome::Failed(message);
                }
                last_error = Some(message);
                continue;
            }
            Err(err) => {
                last_error = Some(format!("Network error: {err}"));
                continue;
            }
        };

        let total_bytes = response.content_length().unwrap_or(0);
        let mut file = match File::create(&temp_dest).await {
            Ok(file) => file,
            Err(err) => return TransferOutcome::Failed(format!("File create error: {err}")),
        };
        let mut downloaded = 0u64;
        let mut stream = response.bytes_stream();
        let mut stream_failed = false;
        loop {
            let chunk = tokio::select! {
                next = stream.next() => next,
                _ = token.cancelled() => {
                    drop(file);
                    let _ = fs::remove_file(&temp_dest).await;
                    return TransferOutcome::Cancelled;
                }
            };
            match chunk {
                None => break,
                Some(Ok(bytes)) => {
                    if let Err(err) = file.write_all(&bytes).await {
                        drop(file);
                        let _ = fs::remove_file(&temp_dest).await;
                        return TransferOutcome::Failed(format!("Write error: {err}"));
                    }
                    downloaded += bytes.len() as u64;
                    let percentage = if total_bytes > 0 {
                        ((downloaded as f64 / total_bytes as f64) * 100.0).min(100.0)
                    } else {
                        0.0
                    };
                    on_progress(percentage);
                }
                Some(Err(err)) => {
                    last_error = Some(format!("Stream read error: {err}"));
                    stream_failed = true;
                    break;
                }
            }
        }
        if stream_failed {
            continue;
        }
        if let Err(err) = file.flush().await {
            last_error = Some(format!("Flush error: {err}"));
            continue;
        }
        drop(file);

        let skipped = match finish_download(&temp_dest, destination, overwrite).await {
            Ok(skipped) => skipped,
            Err(err) => return TransferOutcome::Failed(err),
        };
        on_progress(100.0);
        return TransferOutcome::Completed { skipped };
    }

    let _ = fs::remove_file(&temp_dest).await;
    TransferOutcome::Failed(
        last_error.unwrap_or_else(|| "Download failed after multiple attempts".to_string()),
    )
}

fn publish(temporary: TempPath, destination: &Path, overwrite: bool) -> io::Result<bool> {
    if !overwrite && destination.is_file() {
        return Ok(true);
    }
    let result = if overwrite {
        temporary.persist(destination)
    } else {
        temporary.persist_noclobber(destination)
    };
    match result {
        Ok(()) => Ok(false),
        Err(err)
            if !overwrite
                && err.error.kind() == io::ErrorKind::AlreadyExists
                && destination.is_file() =>
        {
            Ok(true)
        }
        Err(err) => Err(err.error),
    }
}

fn commit_existing(temporary: &str, destination: &str, overwrite: bool) -> Result<bool, String> {
    let path = Path::new(destination);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Create directory error: {e}"))?;
    }
    let file = TempPath::try_from_path(temporary).map_err(|e| e.to_string())?;
    publish(file, path, overwrite).map_err(|e| format!("Rename error: {e}"))
}

pub(crate) async fn finish_download(
    temporary: &str,
    destination: &str,
    overwrite: bool,
) -> Result<bool, String> {
    let temporary = temporary.to_owned();
    let destination = destination.to_owned();
    tokio::task::spawn_blocking(move || commit_existing(&temporary, &destination, overwrite))
        .await
        .map_err(|e| e.to_string())?
}

pub fn commit_file(temporary: &str, destination: &str, overwrite: bool) -> Result<(), String> {
    commit_existing(temporary, destination, overwrite).map(|_| ())
}

pub(super) fn write_output(
    destination: &Path,
    overwrite: bool,
    write: impl FnOnce(&mut std::fs::File) -> io::Result<()>,
) -> Result<(), String> {
    let parent = destination
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| format!("Create directory error: {e}"))?;
    let mut file = NamedTempFile::new_in(parent).map_err(|e| format!("File create error: {e}"))?;
    write(file.as_file_mut())
        .and_then(|_| file.flush())
        .and_then(|_| file.as_file().sync_all())
        .map_err(|e| format!("Write error: {e}"))?;
    publish(file.into_temp_path(), destination, overwrite)
        .map(|_| ())
        .map_err(|e| format!("Rename error: {e}"))
}

pub fn remove_path(path: &str) -> bool {
    let target = Path::new(path);
    let result = if target.is_dir() {
        std::fs::remove_dir_all(target)
    } else {
        std::fs::remove_file(target)
    };
    let temporary = std::fs::remove_file(format!("{path}.pixevaldownloading"));
    [result, temporary].into_iter().all(|result| match result {
        Ok(()) => true,
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    })
}

#[cfg(test)]
mod tests {
    use super::{commit_file, remove_path};

    #[test]
    fn failed_publication_keeps_the_previous_output_and_allows_retry() {
        use std::io::{Error, ErrorKind, Write};
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("成品.epub");
        std::fs::write(&output, b"previous").unwrap();
        let missing = dir.path().join("missing.tmp");
        assert!(commit_file(missing.to_str().unwrap(), output.to_str().unwrap(), true).is_err());
        assert_eq!(std::fs::read(&output).unwrap(), b"previous");
        let result = super::write_output(&output, true, |file| {
            file.write_all(b"partial")?;
            Err(Error::from(ErrorKind::StorageFull))
        });
        assert!(result.is_err());
        assert_eq!(std::fs::read(&output).unwrap(), b"previous");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        super::write_output(&output, true, |file| file.write_all(b"complete")).unwrap();
        assert_eq!(std::fs::read(output).unwrap(), b"complete");
    }

    #[test]
    fn cleanup_reports_partial_failure_and_accepts_already_absent_files() {
        let directory = tempfile::tempdir().unwrap();
        let destination = directory.path().join("work.jpg");
        let partial = directory.path().join("work.jpg.pixevaldownloading");
        std::fs::write(&destination, b"image").unwrap();
        std::fs::create_dir(&partial).unwrap();

        assert!(!remove_path(destination.to_str().unwrap()));
        assert!(!destination.exists());
        std::fs::remove_dir(partial).unwrap();
        assert!(remove_path(destination.to_str().unwrap()));
    }

    #[test]
    fn commit_keeps_existing_destination_until_overwrite() {
        let dir = std::env::temp_dir().join(format!("pixeval-commit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let destination = dir.join("destination.txt");
        let temporary = dir.join("download.tmp");
        std::fs::write(&destination, "old").unwrap();
        std::fs::write(&temporary, "new").unwrap();

        commit_file(
            temporary.to_str().unwrap(),
            destination.to_str().unwrap(),
            false,
        )
        .unwrap();
        assert_eq!(std::fs::read_to_string(&destination).unwrap(), "old");
        assert!(!temporary.exists());

        std::fs::write(&temporary, "new").unwrap();
        commit_file(
            temporary.to_str().unwrap(),
            destination.to_str().unwrap(),
            true,
        )
        .unwrap();
        assert_eq!(std::fs::read_to_string(&destination).unwrap(), "new");
        assert!(!temporary.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
