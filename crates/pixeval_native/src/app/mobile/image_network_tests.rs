use super::*;
use pixeval_maho::{MahoError, MahoResponseData, MahoTransport};
use std::collections::HashMap;
use std::sync::mpsc;
use std::time::{Duration, Instant};

struct Capture(mpsc::Sender<String>);

#[async_trait::async_trait]
impl MahoTransport for Capture {
    async fn send(
        &self,
        _: u64,
        method: String,
        url: String,
        headers: HashMap<String, String>,
        _: Vec<u8>,
    ) -> Result<MahoResponseData, MahoError> {
        assert_eq!(method, "GET");
        assert!(
            headers
                .keys()
                .all(|key| !key.eq_ignore_ascii_case("authorization")
                    && !key.eq_ignore_ascii_case("cookie"))
        );
        self.0.send(url).unwrap();
        Ok(MahoResponseData {
            status: 200,
            headers: HashMap::new(),
            body: b"fixture image".to_vec(),
        })
    }
    fn cancel(&self, _: u64) {}
}

#[test]
fn image_mirror_applies_to_cache_and_downloads_and_keeps_original_cache_keys() {
    let dir = tempfile::tempdir().unwrap();
    let path = |folder| dir.path().join(folder).display().to_string();
    let rt = MobileRuntime::open(MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    })
    .unwrap();
    let (tx, requests) = mpsc::channel();
    let cache = rt.cache();
    let queue = rt.downloads();
    cache.set_transport(Some(Box::new(Capture(tx.clone()))));
    queue.set_transport(Some(Box::new(Capture(tx))));
    rt.edit_preferences(|p| p.mirror_host = Some("mirror.example".into()))
        .unwrap();
    assert!(rt.preferences().configuration().mirror_host.is_none());
    let runner = tokio::runtime::Runtime::new().unwrap();
    let original = "https://i.pximg.net/preview/42.jpg";
    runner
        .block_on(cache.get_or_fetch(original.into(), None, None))
        .unwrap();
    assert_eq!(
        requests.recv_timeout(Duration::from_secs(3)).unwrap(),
        "https://mirror.example/preview/42.jpg"
    );
    assert_eq!(cache.get(original.into()).unwrap(), b"fixture image");
    let image = pixeval_mako::Illustration {
        id: 42,
        page_count: 1,
        meta_single_page: pixeval_mako::MetaSinglePage {
            original_image_url: Some("https://i.pximg.net/original/42.jpg".into()),
        },
        ..Default::default()
    };
    queue.enqueue_illustration(
        image,
        -1,
        "@{id}.@{ext}".into(),
        path("downloads"),
        0,
        String::new(),
    );
    assert_eq!(
        requests.recv_timeout(Duration::from_secs(8)).unwrap(),
        "https://mirror.example/original/42.jpg"
    );
    let deadline = Instant::now() + Duration::from_secs(8);
    while !queue
        .current_page_snapshot()
        .ordinary_items
        .iter()
        .any(|item| item.state == pixeval_download::DownloadState::Completed)
    {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        std::fs::read(dir.path().join("downloads/42.jpg")).unwrap(),
        b"fixture image"
    );
    rt.edit_preferences(|p| p.mirror_host = None).unwrap();
    let direct = "https://i.pximg.net/preview/43.jpg";
    runner
        .block_on(cache.get_or_fetch(direct.into(), None, None))
        .unwrap();
    assert_eq!(
        requests.recv_timeout(Duration::from_secs(3)).unwrap(),
        direct
    );
}
