use pixeval_maho::{MahoError, MahoResponseData, MahoTransport};
use pixeval_mako::{IllustContentType, Illustration, MetaSinglePage};
use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use pixeval_subscription::SubscriptionStatus;
use serde_json::json;
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

struct Feed {
    addr: String,
    interrupted: Arc<AtomicBool>,
    reached_cursor: Arc<AtomicBool>,
}

#[async_trait::async_trait]
impl MahoTransport for Feed {
    async fn send(
        &self,
        _: u64,
        _: String,
        url: String,
        _: HashMap<String, String>,
        _: Vec<u8>,
    ) -> Result<MahoResponseData, MahoError> {
        let url = url::Url::parse(&url).unwrap();
        let body = if url.path() == "/auth/token" {
            json!({"access_token":"test-only","refresh_token":"test-only","expires_in":3600})
        } else {
            let (base, kind) = match url.path() {
                "/v1/user/illusts" => (100, IllustContentType::Illustration),
                "/v1/illust/series" => (200, IllustContentType::Manga),
                path => panic!("Unexpected path {path}"),
            };
            let more = url.query_pairs().any(|(key, _)| key == "offset");
            if more && self.interrupted.load(Ordering::Acquire) {
                self.reached_cursor.store(true, Ordering::Release);
                std::future::pending::<()>().await;
            }
            let indices = if more {
                vec![2]
            } else if self.interrupted.load(Ordering::Acquire) {
                vec![1]
            } else {
                vec![3, 1]
            };
            let rows = indices
                .into_iter()
                .map(|n| Illustration {
                    id: base + n,
                    title: format!("Work {}", base + n),
                    illust_type: kind.clone(),
                    page_count: 1,
                    meta_single_page: MetaSinglePage {
                        original_image_url: Some(format!("http://{}/{}.png", self.addr, base + n)),
                    },
                    ..Default::default()
                })
                .collect::<Vec<_>>();
            let next = (!more).then(|| format!("{}&offset=1", url));
            json!({"illusts":rows, "next_url":next})
        };
        Ok(MahoResponseData {
            status: 200,
            headers: HashMap::new(),
            body: serde_json::to_vec(&body).unwrap(),
        })
    }
    fn cancel(&self, _: u64) {}
}

fn wait(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !condition() {
        assert!(
            Instant::now() < deadline,
            "Timed out waiting for the mobile subscription queue"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn interrupted_author_and_series_sync_download_only_missing_works_and_survive_restart() {
    let temp = tempfile::tempdir().unwrap();
    let path = |name: &str| temp.path().join(name).display().to_string();
    let dirs = MobileDirectories {
        data: path("data"),
        cache: path("cache"),
        downloads: path("downloads"),
    };
    let rt = MobileRuntime::open(dirs.clone()).unwrap();
    rt.edit_preferences(|p| {
        p.cooldown_ms = 0;
        p.download_path_macro = "@{id}.@{ext}".into();
    })
    .unwrap();
    let origin = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let addr = origin.local_addr().unwrap().to_string();
    let serving = std::thread::spawn(move || {
        let mut paths = vec![];
        for _ in 0..6 {
            let (mut socket, _) = origin.accept().unwrap();
            let mut request = String::new();
            BufReader::new(&socket).read_line(&mut request).unwrap();
            let path = request.split_whitespace().nth(1).unwrap().to_owned();
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                path.len(),
                path
            )
            .unwrap();
            paths.push(path);
        }
        paths.sort();
        paths
    });
    let interrupted = Arc::new(AtomicBool::new(true));
    let cursor = Arc::new(AtomicBool::new(false));
    rt.client().set_transport(Some(Box::new(Feed {
        addr,
        interrupted: interrupted.clone(),
        reached_cursor: cursor.clone(),
    })));
    rt.client().set_refresh_token("test-only".into());
    let engine = rt.subscriptions();
    for (target, source, kind) in [(71, 1, 0), (72, 2, 1)] {
        let sub = rt
            .storage()
            .upsert_subscription(
                target,
                source,
                kind,
                "Fixture".into(),
                "user".into(),
                "avatar".into(),
            )
            .unwrap();
        let id = sub.history_entry_id;
        interrupted.store(true, Ordering::Release);
        cursor.store(false, Ordering::Release);
        assert!(engine.queue_sync_subscription(id));
        wait(|| cursor.load(Ordering::Acquire));
        engine.cancel_active();
        wait(|| !engine.is_sync_in_progress());
        let state = engine.get_fetch_state(id).unwrap();
        assert_eq!(
            (state.status, state.total_fetched),
            (SubscriptionStatus::Cancelled, 1)
        );
        interrupted.store(false, Ordering::Release);
        for added in [2, 0] {
            assert!(engine.queue_sync_subscription(id));
            wait(|| !engine.is_sync_in_progress());
            let state = engine.get_fetch_state(id).unwrap();
            assert_eq!(
                (state.status, state.total_fetched),
                (SubscriptionStatus::Completed, added)
            );
        }
        wait(|| {
            rt.download_snapshot_with_subscriptions()
                .unwrap()
                .folders
                .iter()
                .any(|f| f.subscription_id == id && f.completed_count == 3)
        });
    }
    assert_eq!(
        serving.join().unwrap(),
        [
            "/101.png", "/102.png", "/103.png", "/201.png", "/202.png", "/203.png"
        ]
    );
    drop(engine);
    drop(rt);
    let reopened = MobileRuntime::open(dirs).unwrap();
    let folders = reopened
        .download_snapshot_with_subscriptions()
        .unwrap()
        .folders;
    assert_eq!(folders.len(), 2);
    for f in folders {
        assert_eq!((f.completed_count, f.total_count), (3, 3));
        for item in f.items {
            let bytes = std::fs::read_to_string(&item.open_destination).unwrap();
            assert_eq!(bytes, format!("/{}.png", item.key.artwork_id.unwrap()));
        }
    }
}
