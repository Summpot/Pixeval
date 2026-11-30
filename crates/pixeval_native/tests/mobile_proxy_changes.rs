use pixeval_mako::{Illustration, MetaSinglePage};
use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

// The proxy terminates CONNECT before TLS can carry a credential and serves only fixture bytes.
async fn proxy(marker: u8) -> (String, tokio::task::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let thread = tokio::spawn(async move {
        let mut requests = Vec::new();
        for _ in 0..4 {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut input = BufReader::new(&mut stream);
            let mut first = String::new();
            input.read_line(&mut first).await.unwrap();
            let mut headers = input.lines();
            while let Some(line) = headers.next_line().await.unwrap() {
                if line.is_empty() {
                    break;
                }
            }
            if first.starts_with("CONNECT ") {
                stream
                    .write_all(
                        b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    )
                    .await
                    .unwrap();
            } else {
                stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\nConnection: close\r\n\r\n")
                    .await
                    .unwrap();
                stream.write_all(&[marker]).await.unwrap();
            }
            requests.push(first.trim_end().to_owned());
        }
        requests
    });
    (address, thread)
}

#[tokio::test]
async fn changing_the_profile_proxy_updates_login_previews_originals_and_queued_files() {
    let root = tempfile::tempdir().unwrap();
    let path = |name: &str| root.path().join(name).display().to_string();
    let runtime = MobileRuntime::open(MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    })
    .unwrap();
    for marker in [1, 2] {
        let (address, capture) = proxy(marker).await;
        runtime
            .edit_preferences(|p| {
                p.proxy_url = Some(address);
                p.host_ips
                    .insert("oauth.secure.pixiv.net".into(), vec!["127.0.0.1".into()]);
            })
            .unwrap();
        assert!(
            runtime
                .verify_refresh_token("test-only".into())
                .await
                .is_err()
        );
        let origin = format!("http://127.0.0.1:9/run-{marker}");
        let cache = runtime.cache();
        let preview = cache
            .get_or_fetch(format!("{origin}/preview.png"), None, None)
            .await
            .unwrap();
        assert_eq!(preview, vec![marker]);
        let original = cache
            .get_or_fetch_bounded(
                format!("{origin}/original.png"),
                "https://www.pixiv.net/".into(),
                1024,
            )
            .await
            .unwrap();
        assert_eq!(original, vec![marker]);
        let artwork = Illustration {
            id: marker.into(),
            page_count: 1,
            meta_single_page: MetaSinglePage {
                original_image_url: Some(format!("{origin}/download.png")),
            },
            ..Default::default()
        };
        let manager = runtime.downloads();
        let destination = manager.enqueue_illustration(
            artwork,
            -1,
            "@{id}.@{ext}".into(),
            path("downloads"),
            0,
            String::new(),
        );
        let deadline = Instant::now() + Duration::from_secs(10);
        assert!(!destination.is_empty());
        let file = loop {
            let snapshot = manager.current_page_snapshot();
            let item = snapshot
                .ordinary_items
                .iter()
                .find(|item| item.artwork_id == marker.to_string())
                .unwrap();
            assert!(item.error_message.is_none(), "{:?}", item.error_message);
            if item.state == pixeval_download::DownloadState::Completed {
                break item.open_destination.clone();
            }
            assert!(Instant::now() < deadline, "{item:?}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        };
        assert_eq!(std::fs::read(file).unwrap(), vec![marker]);
        let requests = tokio::time::timeout(Duration::from_secs(5), capture)
            .await
            .unwrap()
            .unwrap();
        assert!(requests[0].starts_with("CONNECT oauth.secure.pixiv.net:443 "));
        for (request, leaf) in requests[1..]
            .iter()
            .zip(["preview", "original", "download"])
        {
            assert!(
                request.starts_with("GET ")
                    && request.contains(&format!("/run-{marker}/{leaf}.png ")),
                "{request}"
            );
        }
    }
}
