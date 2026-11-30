use super::*;
use pixeval_maho::{MahoError, MahoResponseData, MahoTransport};
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

struct Markers(Arc<Mutex<VecDeque<(String, Value)>>>);

#[async_trait::async_trait]
impl MahoTransport for Markers {
    async fn send(
        &self,
        _: u64,
        method: String,
        url: String,
        _: HashMap<String, String>,
        _: Vec<u8>,
    ) -> Result<MahoResponseData, MahoError> {
        let (expect, page) = self
            .0
            .lock()
            .unwrap()
            .pop_front()
            .expect("unexpected request");
        assert_eq!((method.as_str(), url.as_str()), ("GET", expect.as_str()));
        Ok(MahoResponseData {
            status: 200,
            headers: HashMap::new(),
            body: serde_json::to_vec(&page).unwrap(),
        })
    }
    fn cancel(&self, _: u64) {}
}

#[tokio::test]
async fn a_marker_after_an_empty_page_is_found_and_invalid_continuations_stop() {
    let endpoint = format!("{APP_API_BASE_URL}/v2/novel/markers");
    let next = format!("{endpoint}?offset=73");
    let book = Novel {
        id: 81,
        ..Default::default()
    };
    let client = MakoClient::new(MakoConfigurationDto {
        cooldown_ms: 0,
        ..Default::default()
    })
    .unwrap();
    client.oauth.set_token_response(TokenResponse {
        access_token: "fixture".into(),
        expires_in: 3600,
        ..Default::default()
    });
    let pages = Arc::new(Mutex::new(VecDeque::new()));
    client.set_transport(Some(Box::new(Markers(pages.clone()))));
    let first = json!({"marked_novels":[], "next_url":next});
    pages.lock().unwrap().extend([
        (endpoint.clone(), first.clone()),
        (
            next.clone(),
            json!({"marked_novels":[{"novel":book,"novel_marker":{"page":12}}],"next_url":null}),
        ),
    ]);
    assert_eq!(client.novel_marker_page(81).await.unwrap(), Some(12));
    pages.lock().unwrap().push_back((
        endpoint.clone(),
        json!({"marked_novels":[],"next_url":null}),
    ));
    assert_eq!(client.novel_marker_page(81).await.unwrap(), None);
    pages
        .lock()
        .unwrap()
        .extend([(endpoint.clone(), first.clone()), (next, first)]);
    assert!(client.novel_marker_page(81).await.is_err());
    pages.lock().unwrap().push_back((
        endpoint,
        json!({"marked_novels":[],"next_url":"https://example.invalid/markers?offset=3"}),
    ));
    assert!(client.novel_marker_page(81).await.is_err());
    assert!(pages.lock().unwrap().is_empty());
}
