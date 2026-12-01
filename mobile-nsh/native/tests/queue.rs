mod common;

use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use serde_json::json;
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::mpsc,
    time::Duration,
};

#[test]
fn pause_resume_and_retry_a_restored_task_from_the_queue() {
    let _profile = common::exclusive_runtime();
    let root = tempfile::tempdir().unwrap();
    let path = |name: &str| root.path().join(name).display().to_string();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/42.png", listener.local_addr().unwrap());
    let runtime = MobileRuntime::open(MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    })
    .unwrap();
    let history = runtime.storage().download();
    let output = path("downloads/42.png");
    history
        .add_or_replace_download_history(
            "42".into(),
            Some("Mako.Model.Illustration".into()),
            output.clone(),
            3,
            Some("Original".into()),
            None,
            json!({"id":42, "title":"河边", "image_urls":{}, "create_date":"2024-01-01T00:00:00Z",
            "user":{"id":9,"name":"作者","account":"artist"}, "page_count":1,
            "meta_single_page":{"original_image_url":url}})
            .to_string(),
        )
        .unwrap();
    history
        .add_or_replace_download_history(
            "1256".into(),
            Some("Mako.Model.Illustration".into()),
            path("downloads/1256.png"),
            7,
            Some("Original".into()),
            None,
            json!({"id":1256, "title":"Blue Sky", "image_urls":{}, "create_date":"2024-01-02T00:00:00Z",
            "user":{"id":9,"name":"作者","account":"artist"}, "page_count":1,
            "meta_single_page":{"original_image_url":"https://example.invalid/1256.png"}})
            .to_string(),
        )
        .unwrap();
    drop(runtime);

    let (release, gate) = mpsc::channel();
    let server = std::thread::spawn(move || {
        for attempt in 0..4 {
            let (mut socket, _) = listener.accept().unwrap();
            let mut lines = BufReader::new(&socket).lines();
            assert!(lines.next().unwrap().unwrap().starts_with("GET /42.png "));
            for line in lines {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            match attempt {
                0 => {
                    socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\nhalf").unwrap();
                    gate.recv_timeout(Duration::from_secs(20)).unwrap();
                }
                1 => socket.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap(),
                // The first response after the explicit retry breaks mid-body.
                // The worker must discard its prefix and fetch the whole file.
                2 => socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\ncut").unwrap(),
                _ => socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\nart data").unwrap(),
            }
        }
    });
    let mut app = common::start(root.path());
    // Drive the portable popup in headless mode. Android and iOS mount
    // a platform-owned menu over the same trigger.
    app.set_environment("use headless popup menu", |environment| {
        environment.os = nsh_core::platform::Os::Windows;
    })
    .unwrap();
    common::open_downloads(&mut app);
    app.press("id:library-ordinary-queue").unwrap();
    app.wait_for("河边").unwrap();
    app.wait_for("id:queue-state-42-paused").unwrap();
    app.wait_for("作者").unwrap();
    assert!(!app.screen().matches("id:queue-progress-42").unwrap());
    app.type_text("id:queue-search", " bLuE ").unwrap();
    app.wait_for("Blue Sky").unwrap();
    assert!(!app.screen().matches("河边").unwrap());
    app.press("id:queue-filter-running").unwrap();
    app.wait_for("没有符合条件的下载任务").unwrap();
    app.press("清除搜索").unwrap();
    app.type_text("id:queue-search", "42").unwrap();
    app.press("id:queue-filter-all").unwrap();
    app.wait_for("河边").unwrap();
    assert!(!app.screen().matches("Blue Sky").unwrap());
    app.press("恢复").unwrap();
    app.wait_for("《河边》的下载进度 · 50%").unwrap();
    app.wait_for("id:queue-state-42-running").unwrap();
    app.press("id:queue-filter-running").unwrap();
    app.wait_for("《河边》的下载进度 · 50%").unwrap();
    app.wait_for("id:queue-state-42-running").unwrap();
    app.press("暂停").unwrap();
    app.wait_for("没有符合条件的下载任务").unwrap();
    assert!(!app.screen().matches("河边").unwrap());
    release.send(()).unwrap();
    assert_eq!(
        history
            .get_download_history_by_destination(output.clone())
            .unwrap()
            .unwrap()
            .state,
        3
    );
    app.back().unwrap();
    app.press("id:library-ordinary-queue").unwrap();
    app.wait_for("恢复").unwrap();
    app.type_text("id:queue-search", "42").unwrap();
    app.press("《河边》的更多操作").unwrap();
    app.choose_menu_item("取消下载").unwrap();
    app.wait_for("id:queue-state-42-cancelled").unwrap();
    app.press("id:queue-filter-cancelled").unwrap();
    app.press("重新下载").unwrap();
    app.wait_for("没有符合条件的下载任务").unwrap();
    app.press("id:queue-filter-all").unwrap();
    app.wait_for("id:queue-state-42-error").unwrap();
    assert!(app.screen().texts().iter().any(|text| text.contains("404")));
    app.press("重试下载").unwrap();
    app.wait_for("id:queue-state-42-completed").unwrap();
    assert!(!app.screen().matches("重试下载").unwrap());
    server.join().unwrap();
    assert_eq!(fs::read(&output).unwrap(), b"art data");
    assert!(!std::path::Path::new(&format!("{output}.pixevaldownloading")).exists());
    app.on_dialog(|_| nsh_testing::DialogAnswer::Dismiss);
    app.press("《河边》的更多操作").unwrap();
    app.choose_menu_item("移除记录").unwrap();
    app.wait_for("《河边》的更多操作").unwrap();
    assert_eq!(history.count_download_history().unwrap(), 2);
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("移除记录".into()));
    app.press("《河边》的更多操作").unwrap();
    app.choose_menu_item("移除记录").unwrap();
    app.wait_for("没有符合条件的下载任务").unwrap();
    assert!(
        history
            .get_download_history_by_destination(output.clone())
            .unwrap()
            .is_none()
    );
    assert_eq!(fs::read(output).unwrap(), b"art data");
    assert_eq!(history.count_download_history().unwrap(), 1);
    app.press("清除搜索").unwrap();
    app.wait_for("Blue Sky").unwrap();
}

#[test]
fn unknown_length_stream_reports_status_until_the_file_completes() {
    let _profile = common::exclusive_runtime();
    let root = tempfile::tempdir().unwrap();
    let path = |name: &str| root.path().join(name).display().to_string();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/stream", listener.local_addr().unwrap());
    let runtime = MobileRuntime::open(MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    }).unwrap();
    let output = path("downloads/77.png");
    runtime.storage().download().add_or_replace_download_history(
        "77".into(), Some("Mako.Model.Illustration".into()), output.clone(), 3,
        Some("Original".into()), None,
        json!({"id":77,"title":"无长度流","image_urls":{},"page_count":1,"create_date":"2024-01-01T00:00:00Z",
            "user":{"id":9,"name":"作者","account":"artist"},"meta_single_page":{"original_image_url":url}}).to_string()
    ).unwrap();
    drop(runtime);
    let (sent, received) = mpsc::channel();
    let (finish, gate) = mpsc::channel();
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        for line in BufReader::new(&socket).lines() {
            if line.unwrap().is_empty() { break; }
        }
        socket.write_all(b"HTTP/1.0 200 OK\r\nConnection: close\r\n\r\nfirst").unwrap();
        sent.send(()).unwrap();
        gate.recv_timeout(Duration::from_secs(20)).unwrap();
        socket.write_all(b"second").unwrap();
    });
    let mut app = common::start(root.path());
    common::open_downloads(&mut app);
    app.press("id:library-ordinary-queue").unwrap();
    app.wait_for("id:queue-state-77-paused").unwrap();
    app.press("恢复").unwrap();
    app.wait_for("id:queue-state-77-running").unwrap();
    received.recv_timeout(Duration::from_secs(10)).unwrap();
    app.wait_for("《无长度流》· 下载中").unwrap();
    assert!(!app.screen().matches("0%").unwrap());
    finish.send(()).unwrap();
    app.wait_for("id:queue-state-77-completed").unwrap();
    app.wait_for("《无长度流》的下载进度 · 100%").unwrap();
    server.join().unwrap();
    assert_eq!(fs::read(output).unwrap(), b"firstsecond");
}
