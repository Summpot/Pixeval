use pixeval_download::DownloadState;
use pixeval_mako::{Illustration, MetaSinglePage, WorkEntry};
use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use pixeval_native::app::mobile_activity::enqueue;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[test]
fn one_active_work_creates_one_file_and_survives_reopening_the_queue() {
    let dir = tempfile::tempdir().unwrap();
    let paths = MobileDirectories {
        data: dir.path().join("data").display().to_string(),
        cache: dir.path().join("cache").display().to_string(),
        downloads: dir.path().join("downloads").display().to_string(),
    };
    let session = MobileRuntime::open(paths.clone()).unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let (received, request) = mpsc::channel();
    let (release, resume) = mpsc::channel();
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(3, 2, image::Rgb([19, 67, 145])))
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    let bytes = out.into_inner();
    let extension = "png";
    let expected = bytes.clone();
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let mut buffer = [0; 4096];
        let _ = socket.read(&mut buffer).unwrap();
        received.send(()).unwrap();
        resume.recv_timeout(Duration::from_secs(20)).unwrap();
        write!(
            socket,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            bytes.len()
        )
        .unwrap();
        socket.write_all(&bytes).unwrap();
    });
    let work = WorkEntry::Illust {
        illustration: Illustration {
            id: 73,
            title: "Fixture art".into(),
            page_count: 1,
            visible: true,
            create_date: "2024-01-01T00:00:00Z".into(),
            meta_single_page: MetaSinglePage {
                original_image_url: Some(format!("http://{address}/fixture.{extension}")),
            },
            ..Default::default()
        },
    };
    assert!(enqueue(&session, work.clone()).unwrap());
    request.recv_timeout(Duration::from_secs(20)).unwrap();
    assert!(!enqueue(&session, work).unwrap());
    release.send(()).unwrap();
    server.join().unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let page = session.downloads().current_page_snapshot();
        assert_eq!(page.ordinary_items.len(), 1);
        let item = &page.ordinary_items[0];
        if item.state == DownloadState::Completed {
            assert_eq!(std::fs::read(&item.open_destination).unwrap(), expected);
            assert!(
                std::path::Path::new(&item.open_destination)
                    .starts_with(std::fs::canonicalize(&paths.downloads).unwrap())
            );
            break;
        }
        assert!(
            Instant::now() < deadline && item.state != DownloadState::Error,
            "{:?}",
            item.error_message
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    drop(session);
    let reopened = MobileRuntime::open(paths).unwrap();
    assert_eq!(
        reopened.downloads().current_page_snapshot().ordinary_items[0].state,
        DownloadState::Completed
    );
}
