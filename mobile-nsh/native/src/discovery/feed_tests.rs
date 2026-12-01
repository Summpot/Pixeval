use super::*;
use pixeval_maho::{MahoError, MahoResponseData, MahoTransport};
use pixeval_mako::{MakoConfigurationDto, TokenResponse};
use serde_json::json;
use std::collections::VecDeque;
use url::Url;

#[test]
fn older_work_and_js_cards_agree_on_missing_metadata() {
    let novel = serde_json::from_value(json!({
        "id": 9007199254740995_i64, "title": "Stored novel",
        "user": {"id": 9, "name": "Reader", "account": "reader"},
        "image_urls": {}, "create_date": ""
    }))
    .unwrap();
    let stored = card(WorkEntry::NovelWork { novel });
    let old_js = nsh_core::element::from_json::<DiscoveryCard>(&json!({
        "id": "9007199254740995", "title": "Stored novel", "kind": "novel",
        "author": "Reader", "ratio": 1.4, "bookmarks": 0, "published": "", "animated": false
    }))
    .unwrap();
    assert_eq!(stored, old_js);
    assert_eq!(stored.page_count, 0);
    assert_eq!(stored.author_avatar, None);
    assert!(!stored.bookmarked && !stored.is_r18 && !stored.is_ai);
}

#[test]
fn partial_illustrations_use_known_page_records_and_drop_untrusted_images() {
    let illustration = serde_json::from_value(json!({
        "id": 42, "title": "Two pages", "type": "manga",
        "user": {"id": 9, "name": "Artist", "account": "artist",
                 "profile_image_urls": {"medium": "https://example.invalid/avatar.jpg"}},
        "image_urls": {"medium": "https://example.invalid/cover.jpg"},
        "meta_pages": [{"image_urls": {}}, {"image_urls": {}}],
        "create_date": "", "restriction_attributes": ["sensitive"]
    }))
    .unwrap();
    let item = card(WorkEntry::Illust { illustration });
    assert_eq!(item.page_count, 2);
    assert_eq!(item.author_avatar, None);
    assert_eq!(item.cover, None);
    assert!(!item.is_ai && !item.is_r18 && !item.bookmarked);
}

#[test]
fn novel_metadata_and_user_card_avatar_use_the_same_allowlist() {
    let user: pixeval_mako::User = serde_json::from_value(json!({
        "id": 9007199254740997_i64, "name": "Novelist", "account": "novelist",
        "profile_image_urls": {"medium": "https://example.invalid/avatar.png",
                               "px_170x170": "https://s.pximg.net/profile.png"}
    }))
    .unwrap();
    let novel = serde_json::from_value(json!({
        "id": 19, "title": "Serial", "user": &user, "image_urls": {},
        "page_count": 3, "novel_ai_type": 2, "is_bookmarked": true,
        "x_restrict": 1, "create_date": ""
    }))
    .unwrap();
    let item = card(WorkEntry::NovelWork { novel });
    let author = user_card(user);
    assert_eq!(author.id, "9007199254740997");
    assert_eq!(
        author.cover.as_deref(),
        Some("https://s.pximg.net/profile.png")
    );
    assert_eq!(item.author_avatar, author.cover);
    assert_eq!(item.page_count, 3);
    assert!(item.is_ai && item.is_r18 && item.bookmarked);
}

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
        let artwork = json!({
            "id": 9007199254740993_i64, "title": "First page", "type": "ugoira",
            "user": { "id": 42, "name": "Example artist", "account": "fixture",
                      "profile_image_urls": { "medium": "https://example.invalid/external.jpg",
                                              "px_50x50": "https://i.pximg.net/avatar.jpg" } },
            "image_urls": { "medium": "https://i.pximg.net.example.invalid/wrong.jpg",
                            "square_medium": "https://i.pximg.net/cover.jpg" },
            "page_count": 4, "is_bookmarked": true, "total_bookmarks": 19,
            "illust_ai_type": 2, "restriction_attributes": ["r18g"],
            "create_date": "2025-10-31T00:00:00Z", "width": 200, "height": 100
        });
        let replies = Arc::new(Mutex::new(VecDeque::from([
            (
                false,
                200,
                json!({"illusts":[artwork], "next_url":format!("https://app-api.pixiv.net{path}?offset=417")}),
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
        // Decode the expected JS shape with the real NSH JsObject adapter.
        let expected = nsh_core::element::from_json::<DiscoveryCard>(&json!({
            "id": "9007199254740993", "kind": "artwork", "title": "First page",
            "author": "Example artist", "authorAvatar": "https://i.pximg.net/avatar.jpg",
            "cover": "https://i.pximg.net/cover.jpg", "ratio": 0.5, "bookmarks": 19,
            "published": "2025-10-31T00:00:00Z", "pageCount": 4, "bookmarked": true,
            "isR18": true, "isAi": true, "animated": true
        }))
        .unwrap();
        assert_eq!(first.items[0], expected);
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
