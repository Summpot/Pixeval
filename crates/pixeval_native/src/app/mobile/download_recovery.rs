use super::{MobileDirectories, MobileRuntime};
use pixeval_download::{DownloadManager, DownloadState, plan::DownloadItemSnapshot};
use pixeval_mako::{Illustration, MetaSinglePage};
use std::path::Path;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

const BODY: &[u8] = b"recovered artwork";
const PHASE: &str = "PIXEVAL_TEST_DOWNLOAD_PHASE";

fn wait_for_item(manager: &DownloadManager, state: DownloadState) -> DownloadItemSnapshot {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let items = manager.current_page_snapshot().ordinary_items;
        let [item] = items.as_slice() else {
            panic!("Expected one download, got {items:?}")
        };
        assert_eq!(item.artwork_id, "42");
        assert!(item.error_message.is_none(), "{item:?}");
        if item.state == state
            && (state != DownloadState::Running || item.progress_percentage > 0.0)
        {
            return item.clone();
        }
        assert!(
            Instant::now() < deadline,
            "Timed out waiting for {state:?}: {item:?}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn run_phase(phase: &str) {
    let root = std::env::current_dir().unwrap();
    let directory = |name| root.join(name).to_str().unwrap().to_owned();
    let runtime = MobileRuntime::open(MobileDirectories {
        data: directory("data"),
        cache: directory("cache"),
        downloads: directory("downloads"),
    })
    .unwrap();
    let manager = runtime.downloads();
    match phase {
        "pause" => {
            let illustration = Illustration {
                id: 42,
                page_count: 1,
                meta_single_page: MetaSinglePage {
                    original_image_url: Some(std::env::var("PIXEVAL_TEST_DOWNLOAD_URL").unwrap()),
                },
                ..Default::default()
            };
            let destination = manager.enqueue_illustration(
                illustration,
                -1,
                "@{id}.@{ext}".into(),
                runtime.directories().downloads,
                0,
                String::new(),
            );
            assert!(!destination.is_empty());
            wait_for_item(&manager, DownloadState::Running);
            runtime.suspend();
            wait_for_item(&manager, DownloadState::Paused);
        }
        "resume" => {
            let paused = wait_for_item(&manager, DownloadState::Paused);
            assert!(manager.resume_work(paused.key));
            let item = wait_for_item(&manager, DownloadState::Running);
            assert!(!Path::new(&item.open_destination).exists());
            // Simulate OS termination without Drop/suspend checkpointing the runtime.
            std::process::exit(0);
        }
        "recover" => {
            let item = wait_for_item(&manager, DownloadState::Completed);
            assert_eq!(std::fs::read(&item.open_destination).unwrap(), BODY);
            assert_eq!(
                std::fs::read_dir(runtime.directories().downloads)
                    .unwrap()
                    .count(),
                1
            );
            assert_eq!(
                runtime
                    .storage()
                    .download()
                    .count_download_history()
                    .unwrap(),
                1
            );
        }
        _ => panic!("Unknown download test phase {phase}"),
    }
}

async fn serve_artwork(listener: &TcpListener, complete: bool) {
    let (socket, _) = listener.accept().await.unwrap();
    let mut stream = BufReader::new(socket);
    let mut line = String::new();
    stream.read_line(&mut line).await.unwrap();
    assert!(line.starts_with("GET /42.jpg "));
    while line != "\r\n" {
        line.clear();
        assert!(stream.read_line(&mut line).await.unwrap() > 0);
    }
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        BODY.len()
    );
    stream.get_mut().write_all(header.as_bytes()).await.unwrap();
    if complete {
        stream.get_mut().write_all(BODY).await.unwrap();
    } else {
        stream.get_mut().write_all(&BODY[..4]).await.unwrap();
        // Keep the response incomplete until the client suspends or exits.
        let _ = stream.read_u8().await;
    }
}

#[test]
fn resumed_download_survives_process_exit() {
    if let Ok(phase) = std::env::var(PHASE) {
        return run_phase(&phase);
    }
    let profile = tempfile::tempdir().unwrap();
    let test_binary = std::env::current_exe().unwrap();
    let test_name = format!(
        "{}::resumed_download_survives_process_exit",
        module_path!().split_once("::").unwrap().1
    );
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            for phase in ["pause", "resume", "recover"] {
                let mut child = tokio::process::Command::new(&test_binary)
                    .args(["--exact", &test_name, "--nocapture"])
                    .env(PHASE, phase)
                    .env(
                        "PIXEVAL_TEST_DOWNLOAD_URL",
                        format!("http://{}/42.jpg", listener.local_addr().unwrap()),
                    )
                    .current_dir(profile.path())
                    .kill_on_drop(true)
                    .spawn()
                    .unwrap();
                tokio::time::timeout(Duration::from_secs(45), async {
                    tokio::join!(
                        async {
                            assert!(
                                child.wait().await.unwrap().success(),
                                "Failed during {phase}"
                            )
                        },
                        serve_artwork(&listener, phase == "recover"),
                    );
                })
                .await
                .unwrap_or_else(|_| panic!("Timed out during {phase}"));
            }
        });
}
