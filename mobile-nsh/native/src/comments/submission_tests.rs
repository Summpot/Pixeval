use super::*;
use crate::comment_drafts;
use pixeval_maho::{MahoError, MahoResponseData, MahoTransport};
use pixeval_mako::{MakoClient, MakoConfigurationDto, TokenResponse};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

struct Reply {
    text: Option<String>,
    stamp: Option<i64>,
    status: u16,
    body: Vec<u8>,
}

struct ThreadServer(Arc<Mutex<VecDeque<Reply>>>);

#[async_trait::async_trait]
impl MahoTransport for ThreadServer {
    async fn send(
        &self,
        _: u64,
        method: String,
        url: String,
        _: HashMap<String, String>,
        body: Vec<u8>,
    ) -> Result<MahoResponseData, MahoError> {
        assert_eq!(method, "POST");
        let (status, body) = if url.ends_with("/auth/token") {
            (
                200,
                serde_json::to_vec(&TokenResponse {
                    access_token: "fixture-access".into(),
                    refresh_token: "fixture-refresh".into(),
                    expires_in: 3600,
                    ..Default::default()
                })
                .unwrap(),
            )
        } else {
            assert_eq!(url, "https://app-api.pixiv.net/v1/novel/comment/add");
            let reply = self
                .0
                .lock()
                .unwrap()
                .pop_front()
                .expect("unexpected comment submission");
            let fields: HashMap<_, _> = url::form_urlencoded::parse(&body).into_owned().collect();
            assert_eq!(fields["novel_id"], "71");
            assert_eq!(fields["parent_comment_id"], "83");
            assert_eq!(fields.get("comment"), reply.text.as_ref());
            assert_eq!(
                fields.get("stamp_id"),
                reply.stamp.map(|id| id.to_string()).as_ref()
            );
            (reply.status, reply.body)
        };
        Ok(MahoResponseData {
            status,
            body,
            headers: HashMap::new(),
        })
    }
    fn cancel(&self, _: u64) {}
}

#[tokio::test]
async fn rejected_replies_keep_the_draft_editable_and_unconfirmed_posts_stay_locked() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let thread = Thread {
        work: LinkTarget {
            kind: "novel".into(),
            id: "71".into(),
        },
        parent: Some("83".into()),
    };
    let full_text = "文".repeat(140);
    let cases = [
        (Some(full_text.as_str()), None, 403, "{}"),
        (Some(full_text.as_str()), None, 200, "{}"),
        (Some("(smile)"), None, 200, "{}"),
        (None, Some(301), 200, "{}"),
        (Some("断线"), None, 200, "{"),
    ];
    let replies = Arc::new(Mutex::new(
        cases
            .iter()
            .map(|(text, stamp, status, body)| Reply {
                text: text.map(str::to_owned),
                stamp: *stamp,
                status: *status,
                body: body.as_bytes().to_vec(),
            })
            .collect(),
    ));
    let client = MakoClient::new(MakoConfigurationDto {
        cooldown_ms: 0,
        ..Default::default()
    })
    .unwrap();
    client.set_transport(Some(Box::new(ThreadServer(replies.clone()))));
    client.set_refresh_token("fixture-refresh".into());
    for (text, stamp, status, body) in cases {
        let draft = text.unwrap_or("保留到下一条");
        comment_drafts::write(root, &thread, draft).unwrap();
        let guard = comment_drafts::begin(root, &thread).unwrap();
        let response = client
            .add_work_comment(true, 71, text.unwrap_or("").into(), Some(83), stamp)
            .await;
        match Submission::from_response(response) {
            Ok(resolved) => {
                let result = resolved.finish(root, &thread, text, guard);
                assert_eq!(result.is_ok(), status == 200);
                assert!(!comment_drafts::pending(root, &thread).unwrap());
                let expected = if result.is_ok() && text.is_some() {
                    ""
                } else {
                    draft
                };
                assert_eq!(comment_drafts::read(root, &thread).unwrap(), expected);
            }
            Err(_) => {
                assert_eq!(body, "{");
                drop(guard);
                assert!(comment_drafts::begin(root, &thread).is_err());
                assert_eq!(comment_drafts::read(root, &thread).unwrap(), draft);
            }
        }
    }
    assert!(replies.lock().unwrap().is_empty());
}
