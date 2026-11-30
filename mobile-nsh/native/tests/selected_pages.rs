use pixeval_download::DownloadState;
use pixeval_mako::{Illustration, ImageUrls, MetaPage};
use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use pixeval_native::app::mobile_activity::enqueue_pages;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

#[test]
fn selected_manga_pages_keep_independent_queue_keys_and_correct_files_after_restart() {
    let dir = tempfile::tempdir().unwrap();
    let paths = MobileDirectories {
        data: dir.path().join("data").display().to_string(),
        cache: dir.path().join("cache").display().to_string(),
        downloads: dir.path().join("downloads").display().to_string(),
    };
    let session = MobileRuntime::open(paths.clone()).unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let addr = listener.local_addr().unwrap();
    let art = Illustration {
        id: 77,
        page_count: 4,
        title: "多页".into(),
        create_date: "2024-01-01T00:00:00Z".into(),
        meta_pages: (1..=4)
            .map(|p| MetaPage {
                image_urls: ImageUrls {
                    original: Some(format!("http://{addr}/{p}.png")),
                    ..Default::default()
                },
            })
            .collect(),
        ..Default::default()
    };
    assert!(enqueue_pages(&session, art.clone(), vec![2, 5]).is_err());
    let previous = session.preferences().download_path_macro;
    session
        .edit_preferences(|p| p.download_path_macro = "@{id}.@{ext}".into())
        .unwrap();
    assert!(enqueue_pages(&session, art.clone(), vec![1, 3]).is_err());
    assert!(
        session
            .downloads()
            .current_page_snapshot()
            .ordinary_items
            .is_empty()
    );
    session
        .edit_preferences(|p| p.download_path_macro = previous)
        .unwrap();
    let server = std::thread::spawn(move || {
        let mut got = vec![];
        for _ in 0..2 {
            let (mut socket, _) = listener.accept().unwrap();
            let mut header = String::new();
            BufReader::new(&socket).read_line(&mut header).unwrap();
            let page = match header.split_whitespace().nth(1).unwrap() {
                "/1.png" => 1,
                "/3.png" => 3,
                other => panic!("unexpected page {other}"),
            };
            let mut out = std::io::Cursor::new(Vec::new());
            image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
                2,
                2,
                image::Rgb([page, 0, 0]),
            ))
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
            let bytes = out.into_inner();
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                bytes.len()
            )
            .unwrap();
            socket.write_all(&bytes).unwrap();
            got.push(page);
        }
        got.sort();
        got
    });
    let (added, failed, error) = enqueue_pages(&session, art, vec![3, 1, 3]).unwrap();
    assert_eq!(added, 2, "{error}");
    assert!(failed.is_empty());
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let rows = session.downloads().current_page_snapshot().ordinary_items;
        assert_eq!(rows.len(), 2);
        if rows
            .iter()
            .all(|item| item.state == DownloadState::Completed)
        {
            break;
        }
        assert!(
            Instant::now() < deadline && rows.iter().all(|r| r.state != DownloadState::Error),
            "{rows:?}"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    assert_eq!(server.join().unwrap(), vec![1, 3]);
    drop(session);
    let reopened = MobileRuntime::open(paths).unwrap();
    let rows = reopened.downloads().current_page_snapshot().ordinary_items;
    assert_eq!(rows.len(), 2);
    assert_ne!(rows[0].key.destination, rows[1].key.destination);
    for row in rows {
        assert_eq!(row.state, DownloadState::Completed);
        let pixel = image::open(&row.open_destination).unwrap().to_rgb8()[(0, 0)][0];
        assert!(
            row.open_destination
                .ends_with(&format!("77p{}.png", pixel - 1))
        );
    }
}
