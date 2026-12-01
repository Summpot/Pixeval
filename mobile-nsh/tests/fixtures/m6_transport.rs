// Compiled only in the separate Android fixture built by offline_candidate.py.
use super::{MahoError, MahoResponseData, MahoTransport};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::{LazyLock, Mutex};

const DIR: &str = "/data/user/0/io.github.pixeval.tests.offline/files";
static CALLS: LazyLock<Mutex<HashMap<String, usize>>> = LazyLock::new(Mutex::default);

#[derive(Deserialize)]
struct Route {
    name: String,
    method: String,
    host: String,
    path: String,
    #[serde(default)]
    query: HashMap<String, String>,
    #[serde(default)]
    form: HashMap<String, String>,
    replies: Vec<(u16, Value)>,
}

pub(super) struct Offline;

#[async_trait::async_trait]
impl MahoTransport for Offline {
    async fn send(
        &self,
        _: u64,
        method: String,
        url: String,
        _: HashMap<String, String>,
        body: Vec<u8>,
    ) -> Result<MahoResponseData, MahoError> {
        let parsed = url::Url::parse(&url).expect("valid Maho request URL");
        let routes: Vec<Route> = File::open(format!("{DIR}/responses.json"))
            .ok()
            .and_then(|file| serde_json::from_reader(file).ok())
            .unwrap_or_default();
        let query: HashMap<_, _> = parsed.query_pairs().into_owned().collect();
        let form: HashMap<_, _> = url::form_urlencoded::parse(&body).into_owned().collect();
        let matched = routes.into_iter().find(|r| {
            r.method == method
                && Some(r.host.as_str()) == parsed.host_str()
                && r.path == parsed.path()
                && r.query.iter().all(|(k, v)| query.get(k) == Some(v))
                && r.form.iter().all(|(k, v)| form.get(k) == Some(v))
        });
        let (status, response, label) =
            if let Some(route) = matched.filter(|r| !r.replies.is_empty()) {
                let mut counts = CALLS.lock().unwrap();
                let visits = counts.entry(route.name.clone()).or_default();
                let (status, response) = &route.replies[(*visits).min(route.replies.len() - 1)];
                *visits += 1;
                (*status, response.clone(), route.name)
            } else {
                (
                    404,
                    serde_json::json!({"error":{"message":"No fixture response"}}),
                    "unmatched".into(),
                )
            };
        // Keep headers, request bodies, query strings and credentials out of the trace.
        if let Ok(mut log) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(format!("{DIR}/requests.tsv"))
        {
            let _ = writeln!(log, "{method}\t{}\t{label}\t{status}", parsed.path());
        }
        // Fixed image bytes allow rendering tests to exercise the normal decoder.
        let payload = if let Some(png) = response.get("fixture_png") {
            serde_json::from_value::<Vec<u8>>(png.clone()).expect("valid fixture image bytes")
        } else {
            serde_json::to_vec(&response).unwrap()
        };
        Ok(MahoResponseData {
            status,
            headers: HashMap::new(),
            body: payload,
        })
    }
    fn cancel(&self, _: u64) {}
}
