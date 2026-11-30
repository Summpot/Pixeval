use super::*;
use pixeval_maho::{MahoError, MahoResponseData, MahoTransport};
use pixeval_mako::{Illustration, MakoConfigurationDto, TokenResponse};
use serde_json::json;
use std::collections::VecDeque;
use url::Url;

struct FeedServer {
    path: &'static str,
    replies: Arc<Mutex<VecDeque<(bool, u16, serde_json::Value)>>>,
}

#[async_trait::async_trait]
impl MahoTransport for FeedServer {
    async fn send(
        &self,
        _: u64,
        method: String,
        url: String,
        headers: HashMap<String, String>,
        _: Vec<u8>,
    ) -> Result<MahoResponseData, MahoError> {
        let url = Url::parse(&url).unwrap();
        let (status, body) = if url.path() == "/auth/token" {
            assert_eq!(method, "POST");
            (
                200,
                json!(TokenResponse {
                    access_token: "fixture-access".into(),
                    refresh_token: "fixture-refresh".into(),
                    expires_in: 3600,
                    ..Default::default()
                }),
            )
        } else {
            assert_eq!(method, "GET");
            assert_eq!(url.host_str(), Some("app-api.pixiv.net"));
            assert_eq!(url.path(), self.path);
            assert!(
                headers
                    .iter()
                    .any(|(key, value)| key.eq_ignore_ascii_case("authorization")
                        && value.eq_ignore_ascii_case("Bearer fixture-access"))
            );
            let (continuation, status, body) = self
                .replies
                .lock()
                .unwrap()
                .pop_front()
                .expect("unexpected request");
            assert_eq!(
                url.query_pairs()
                    .any(|(key, value)| key == "offset" && value == "417"),
                continuation
            );
            (status, body)
        };
        Ok(MahoResponseData {
            status,
            body: serde_json::to_vec(&body).unwrap(),
            headers: HashMap::new(),
        })
    }

    fn cancel(&self, _: u64) {}
}

#[tokio::test]
async fn mobile_discovery_sources_follow_the_server_cursor_and_preserve_it_on_failure() {
    for (source, path) in [
        ("recommend", "/v1/illust/recommended"),
        ("following", "/v2/illust/follow"),
        ("new", "/v1/illust/new"),
        ("ranking", "/v1/illust/ranking"),
        ("mypixiv", "/v2/illust/mypixiv"),
    ] {
        let client = MakoClient::new(MakoConfigurationDto {
            cooldown_ms: 0,
            ..Default::default()
        })
        .unwrap();
        let card = Illustration {
            id: 9101,
            title: "First page".into(),
            ..Default::default()
        };
        let replies = Arc::new(Mutex::new(VecDeque::from([
            (
                false,
                200,
                json!({"illusts":[card], "next_url":format!("https://app-api.pixiv.net{path}?offset=417")}),
            ),
            (
                true,
                403,
                json!({"error":{"message":"Access restricted","user_message":"Access restricted"}}),
            ),
            (true, 200, json!({"illusts":[], "next_url":null})),
        ])));
        client.set_transport(Some(Box::new(FeedServer {
            path,
            replies: replies.clone(),
        })));
        client.set_refresh_token("fixture-refresh".into());
        let feed = open_feed(
            &client,
            7,
            FeedOptions {
                source: source.into(),
                kind: "illust".into(),
                rank: "day".into(),
                private: false,
                date: String::new(),
                bookmark_tag: String::new(),
            },
        )
        .unwrap();
        let cursor = Cursor::new(1, Results::Works(feed));
        let first = cursor.page().await.unwrap();
        assert!(!first.exhausted);
        assert_eq!(first.items.len(), 1);
        assert_eq!(first.items[0].id, "9101");
        assert_eq!(first.items[0].title, "First page");
        assert!(
            cursor.page().await.is_err(),
            "{source} hid the access error"
        );
        let last = cursor.page().await.unwrap();
        assert!(last.exhausted && last.items.is_empty());
        assert!(cursor.page().await.unwrap().exhausted);
        assert!(replies.lock().unwrap().is_empty());
    }
}
