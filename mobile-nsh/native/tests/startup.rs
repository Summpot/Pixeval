mod common;

use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use serde_json::json;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

#[test]
fn cold_start_retries_profile_and_recovers_only_interrupted_downloads() {
    let root = tempfile::tempdir().unwrap();
    let path = |name: &str| root.path().join(name).display().to_string();
    let directories = MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/42.png", listener.local_addr().unwrap());
    let payload = json!({
        "id": 42, "title": "原图", "image_urls": {}, "create_date": "2024-01-01T00:00:00Z",
        "user": {"id": 9, "name": "作者", "account": "artist"}, "page_count": 1,
        "meta_single_page": {"original_image_url": url}
    });
    let output = path("downloads/42.png");
    let paused = path("downloads/paused.png");
    let runtime = MobileRuntime::open(directories.clone()).unwrap();
    let history = runtime.storage().download();
    for (destination, state) in [(&output, 2), (&paused, 3)] {
        history
            .add_or_replace_download_history(
                "42".into(),
                Some("Mako.Model.Illustration".into()),
                destination.clone(),
                state,
                Some("Original".into()),
                None,
                payload.to_string(),
            )
            .unwrap();
    }
    drop(runtime);
    let partial = format!("{output}.pixevaldownloading");
    fs::write(&partial, b"incomplete").unwrap();
    let preferences = path("profile/mobile.json");
    fs::write(&preferences, b"{").unwrap();
    let mut app = common::start(root.path());
    app.wait_for("重试").unwrap();
    assert_eq!(fs::read(&partial).unwrap(), b"incomplete");
    fs::remove_file(preferences).unwrap();
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let mut headers = BufReader::new(&socket).lines();
        assert!(headers.next().unwrap().unwrap().starts_with("GET /42.png "));
        for header in headers {
            if header.unwrap().is_empty() {
                break;
            }
        }
        socket
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\nart data")
            .unwrap();
    });
    app.press("重试").unwrap();
    app.wait_for("id:home-ready").unwrap();
    let state = |path: &str| {
        history
            .get_download_history_by_destination(path.into())
            .unwrap()
            .unwrap()
            .state
    };
    // The worker updates SQLite independently of NSH screen changes.
    let deadline = Instant::now() + Duration::from_secs(10);
    while state(&output) != 7 {
        assert!(
            Instant::now() < deadline,
            "download state {}",
            state(&output)
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    server.join().unwrap();
    assert_eq!(fs::read(&output).unwrap(), b"art data");
    assert!(!std::path::Path::new(&partial).exists());
    assert_eq!(state(&paused), 3);
    assert_eq!(fs::read_dir(&directories.downloads).unwrap().count(), 1);
    assert_eq!(history.count_download_history().unwrap(), 2);
}
