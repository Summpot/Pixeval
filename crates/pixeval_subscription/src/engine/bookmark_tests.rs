use super::*;
use pixeval_maho::{MahoError, MahoResponseData, MahoTransport};
use pixeval_mako::{
    IllustContentType, Illustration, MakoConfigurationDto, MetaSinglePage, Novel, TokenResponse,
};
use serde_json::{Value, json};
use std::path::Path;
use url::Url;

fn work(id: i64, kind: u32) -> Value {
    if kind == 2 {
        json!(Novel {
            id,
            title: format!("Novel {id}"),
            ..Default::default()
        })
    } else {
        json!(Illustration {
            id,
            title: format!("Work {id}"),
            page_count: 1,
            illust_type: if kind == 1 {
                IllustContentType::Manga
            } else {
                IllustContentType::Illustration
            },
            meta_single_page: MetaSinglePage {
                original_image_url: Some(format!("http://127.0.0.1:9/{id}.png"))
            },
            ..Default::default()
        })
    }
}

struct Bookmarks {
    kind: u32,
    requested: Arc<Mutex<Vec<String>>>,
}

#[async_trait::async_trait]
impl MahoTransport for Bookmarks {
    async fn send(
        &self,
        _: u64,
        _: String,
        url: String,
        _: HashMap<String, String>,
        _: Vec<u8>,
    ) -> Result<MahoResponseData, MahoError> {
        let url = Url::parse(&url).unwrap();
        let body = if url.path() == "/auth/token" {
            json!(TokenResponse {
                access_token: "fixture-access".into(),
                refresh_token: "fixture-refresh".into(),
                expires_in: 3600,
                ..Default::default()
            })
        } else {
            let (path, field) = if self.kind == 2 {
                ("/v1/user/bookmarks/novel", "novels")
            } else {
                ("/v1/user/bookmarks/illust", "illusts")
            };
            assert_eq!(url.path(), path);
            let visibility = url
                .query_pairs()
                .find(|(k, _)| k == "restrict")
                .unwrap()
                .1
                .into_owned();
            let ids = match visibility.as_str() {
                "public" => [1, 2],
                "private" => [3, 4],
                value => panic!("unexpected restrict={value}"),
            };
            self.requested.lock().push(visibility);
            json!({(field): ids.map(|id| work(id, self.kind)), "next_url": null})
        };
        Ok(MahoResponseData {
            status: 200,
            body: serde_json::to_vec(&body).unwrap(),
            headers: HashMap::new(),
        })
    }
    fn cancel(&self, _: u64) {}
}

#[tokio::test]
async fn own_bookmark_visibility_streams_stop_independently() {
    for kind in [0, 1, 2] {
        let temp = tempfile::tempdir().unwrap();
        let storage = Arc::new(StorageEngine::new(":memory:".into()).unwrap());
        let sub = storage
            .upsert_subscription(
                42,
                0,
                kind,
                "Fixture".into(),
                "Owner".into(),
                "Avatar".into(),
            )
            .unwrap();
        let client = MakoClient::new(MakoConfigurationDto {
            cooldown_ms: 0,
            ..Default::default()
        })
        .unwrap();
        let requested = Arc::new(Mutex::new(Vec::new()));
        client.set_transport(Some(Box::new(Bookmarks {
            kind,
            requested: requested.clone(),
        })));
        client.set_refresh_token("fixture-refresh".into());
        let downloads = DownloadManager::new(1, None, None);
        let config = SubscriptionSyncConfig {
            download_path_macro: "@{id}.@{ext}".into(),
            base_download_dir: temp.path().to_str().unwrap().into(),
            overwrite: false,
            duplicate_stop_threshold: 2,
            my_user_id: Some(42),
        };
        let existing = |id| {
            let probe = downloads.plan_pixiv_probe(
                work(id, kind).to_string(),
                kind == 2,
                -1,
                config.download_path_macro.clone(),
                config.base_download_dir.clone(),
                sub.history_entry_id,
                "Bookmarks".into(),
            );
            assert!(!probe.probe_paths.is_empty());
            for path in probe.probe_paths {
                assert!(Path::new(&path).starts_with(temp.path()));
                std::fs::create_dir_all(Path::new(&path).parent().unwrap()).unwrap();
                std::fs::write(path, b"previously saved").unwrap();
            }
        };
        for id in [1, 2, 3] {
            existing(id);
        }
        let sync = SubscriptionSync::new(Some(2), None);
        let cancelled = CancellationToken::new();
        cancelled.cancel();
        SubscriptionSync::sync_subscription_internal(
            &sync.inner,
            sub.clone(),
            storage.clone(),
            client.clone(),
            downloads.clone(),
            &config,
            None,
            cancelled,
        )
        .await;
        assert!(requested.lock().is_empty());
        assert_eq!(storage.latest_subscription_sync().unwrap(), None);
        for expected in [1, 0] {
            let fetched = SubscriptionSync::sync_subscription_internal(
                &sync.inner,
                sub.clone(),
                storage.clone(),
                client.clone(),
                downloads.clone(),
                &config,
                None,
                CancellationToken::new(),
            )
            .await;
            assert_eq!(fetched, expected, "work kind {kind}");
            assert_eq!(
                requested.lock().drain(..).collect::<Vec<_>>(),
                ["public", "private"]
            );
            assert_eq!(
                sync.get_fetch_state(sub.history_entry_id).unwrap().status,
                SubscriptionStatus::Completed
            );
            existing(4);
        }
        assert!(storage.latest_subscription_sync().unwrap().unwrap() > 0);
    }
}
