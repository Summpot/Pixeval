use pixeval_download::DownloadState;
use pixeval_maho::{MahoError, MahoResponseData, MahoTransport};
use pixeval_mako::{IllustContentType, Illustration, MetaSinglePage, WorkEntry};
use pixeval_native::app::{
    mobile::{MobileDirectories, MobileRuntime},
    mobile_activity,
};
use serde_json::json;
use std::{
    collections::HashMap,
    path::PathBuf,
    time::{Duration, Instant},
};

struct Metadata(String);

#[async_trait::async_trait]
impl MahoTransport for Metadata {
    async fn send(
        &self,
        _: u64,
        _: String,
        url: String,
        _: HashMap<String, String>,
        _: Vec<u8>,
    ) -> Result<MahoResponseData, MahoError> {
        let body = match url::Url::parse(&url).unwrap().path() {
            "/auth/token" => {
                json!({"access_token":"fixture", "refresh_token":"fixture", "expires_in":3600})
            }
            "/v1/ugoira/metadata" => json!({"ugoira_metadata":{
                "zip_urls":{"medium":format!("{}/original.zip", self.0)},
                "frames":[{"file":"z.png","delay":80},{"file":"a.png","delay":140},{"file":"m.png","delay":270}]
            }}),
            path => panic!("Unexpected API request {path}"),
        };
        Ok(MahoResponseData {
            status: 200,
            headers: HashMap::new(),
            body: serde_json::to_vec(&body).unwrap(),
        })
    }

    fn cancel(&self, _: u64) {}
}

#[test]
#[ignore = "run mobile-nsh/tests/ugoira_outputs.py with a loopback origin and independent decoder"]
fn produce_ugoira_outputs() {
    let root = PathBuf::from(std::env::var_os("PIXEVAL_UGOIRA_OUTPUT").unwrap());
    let origin = std::env::var("PIXEVAL_UGOIRA_ORIGIN").unwrap();
    assert!(root.is_dir() && root.read_dir().unwrap().next().is_none());
    let paths = MobileDirectories {
        data: root.join("data").display().to_string(),
        cache: root.join("cache").display().to_string(),
        downloads: root.join("downloads").display().to_string(),
    };
    let session = MobileRuntime::open(paths.clone()).unwrap();
    session
        .client()
        .set_transport(Some(Box::new(Metadata(origin.clone()))));
    session.client().set_refresh_token("fixture".into());
    for (id, format) in [(11, "Gif"), (12, "Apng"), (13, "Webp"), (14, "OriginalZip")] {
        session
            .edit_preferences(|prefs| {
                prefs.download_path_macro = "动画@{id}.@{ext}".into();
                prefs.ugoira_format = format.into();
            })
            .unwrap();
        let art = Illustration {
            id,
            title: format!("动图 {id}"),
            page_count: 1,
            illust_type: IllustContentType::Ugoira,
            create_date: "2024-01-01T00:00:00Z".into(),
            meta_single_page: MetaSinglePage {
                original_image_url: Some(format!("{origin}/ugoira0.png")),
            },
            ..Default::default()
        };
        assert!(
            mobile_activity::enqueue(&session, WorkEntry::Illust { illustration: art }).unwrap()
        );
        let deadline = Instant::now() + Duration::from_secs(40);
        loop {
            let items = session.downloads().current_page_snapshot().ordinary_items;
            if items
                .iter()
                .all(|row| row.state == DownloadState::Completed)
                && items.len() == (id - 10) as usize
            {
                break;
            }
            assert!(
                items.iter().all(|row| row.state != DownloadState::Error)
                    && Instant::now() < deadline,
                "{items:?}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    drop(session);
    let reopened = MobileRuntime::open(paths).unwrap();
    let rows = reopened.downloads().current_page_snapshot().ordinary_items;
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().all(|row| row.state == DownloadState::Completed
        && std::path::Path::new(&row.open_destination).is_file()));
}
