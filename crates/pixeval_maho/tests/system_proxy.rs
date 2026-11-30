use pixeval_maho::{MahoHttpClient, system_proxy};
use std::{io, sync::OnceLock, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
};

static PROXY: OnceLock<String> = OnceLock::new();

fn select(origin: &str) -> io::Result<Option<String>> {
    let uri: http::Uri = origin.parse().unwrap();
    match uri.host() {
        Some("fixture.invalid") => Ok(PROXY.get().cloned()),
        Some("127.0.0.1") => Ok(None),
        _ => Err(io::Error::other("unsupported proxy")),
    }
}

#[tokio::test]
async fn uses_the_system_route_for_each_origin_and_the_correct_http_request_form() {
    async fn server() -> (String, tokio::task::JoinHandle<String>) {
        let listen = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listen.local_addr().unwrap());
        let task = tokio::spawn(async move {
            let (mut stream, _) = listen.accept().await.unwrap();
            let mut input = BufReader::new(&mut stream);
            let mut first = String::new();
            input.read_line(&mut first).await.unwrap();
            loop {
                let mut line = String::new();
                if input.read_line(&mut line).await.unwrap() == 0 || line == "\r\n" {
                    break;
                }
            }
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
                .await
                .unwrap();
            first.trim_end().to_owned()
        });
        (url, task)
    }
    let (proxy, proxied) = server().await;
    let (direct, excluded) = server().await;
    PROXY.set(proxy).unwrap();
    system_proxy::register_system_proxy(select);
    let client = MahoHttpClient::new(Default::default(), Some(system_proxy::SYSTEM_PROXY.into()));
    for url in [
        "http://fixture.invalid/a.jpg".to_string(),
        format!("{direct}/b.jpg"),
    ] {
        let response = tokio::time::timeout(Duration::from_secs(5), client.get(&url).send())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(response.text().await.unwrap(), "ok");
    }
    assert_eq!(
        proxied.await.unwrap(),
        "GET http://fixture.invalid/a.jpg HTTP/1.1"
    );
    assert_eq!(excluded.await.unwrap(), "GET /b.jpg HTTP/1.1");
    assert!(
        client
            .get("http://unsupported.invalid/")
            .send()
            .await
            .is_err()
    );
}
