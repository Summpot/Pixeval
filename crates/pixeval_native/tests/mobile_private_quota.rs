use pixeval_download::{DownloadState, plan::DownloadItemSnapshot};
use pixeval_mako::{Illustration, MetaSinglePage, WorkEntry};
use pixeval_native::app::{
    mobile::{MobileDirectories, MobileRuntime},
    mobile_activity::enqueue,
};
use std::{
    fs,
    io::Write,
    path::PathBuf,
    time::{Duration, Instant},
};

fn wait_for(session: &MobileRuntime, wanted: DownloadState) -> DownloadItemSnapshot {
    let until = Instant::now() + Duration::from_secs(60);
    loop {
        let rows = session.downloads().current_page_snapshot().ordinary_items;
        assert_eq!(rows.len(), 1);
        let row = rows.into_iter().next().unwrap();
        if row.state == wanted {
            return row;
        }
        assert!(Instant::now() < until, "{row:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
#[ignore = "run mobile-nsh/tests/private_quota.py on a disposable emulator"]
fn retry_after_private_volume_fills() {
    let root = PathBuf::from(std::env::var_os("PIXEVAL_QUOTA_TEST").unwrap());
    let volume = root.join("downloads");
    let paths = MobileDirectories {
        data: root.join("data").display().to_string(),
        cache: root.join("cache").display().to_string(),
        downloads: volume.display().to_string(),
    };
    let expected = fs::read(root.join("reference.png")).unwrap();
    let session = MobileRuntime::open(paths.clone()).unwrap();
    session
        .edit_preferences(|p| {
            p.download_path_macro = "@{id}.@{ext}".into();
            p.overwrite = true;
        })
        .unwrap();
    let previous = volume.join("73.png");
    fs::write(&previous, b"previous version").unwrap();
    let neighbor = volume.join("keep");
    fs::write(&neighbor, b"preserve adjacent file").unwrap();
    let filler = volume.join("fixture-reservation");
    let mut reserved = fs::File::create_new(&filler).unwrap();
    let full = reserved.write_all(&vec![42; 256 * 1024]).unwrap_err();
    assert_eq!(full.raw_os_error(), Some(28), "{full}");
    drop(reserved);

    let work = Illustration {
        id: 73,
        title: "Private volume recovery".into(),
        visible: true,
        page_count: 1,
        create_date: "2024-01-01T00:00:00Z".into(),
        meta_single_page: MetaSinglePage {
            original_image_url: Some(std::env::var("PIXEVAL_QUOTA_URL").unwrap()),
        },
        ..Default::default()
    };
    assert!(enqueue(&session, WorkEntry::Illust { illustration: work }).unwrap());
    let failed = wait_for(&session, DownloadState::Error);
    assert!(
        failed
            .error_message
            .as_ref()
            .is_some_and(|s| s.contains("os error 28"))
    );
    println!("Private volume full: {:?}", failed.error_message);
    assert_eq!(fs::read(&neighbor).unwrap(), b"preserve adjacent file");
    assert_eq!(fs::read(&previous).unwrap(), b"previous version");
    assert_eq!(fs::read_dir(&volume).unwrap().count(), 3);
    drop(session);

    let restored = MobileRuntime::open(paths.clone()).unwrap();
    let restored_row = wait_for(&restored, DownloadState::Error);
    assert_eq!(failed.key, restored_row.key);
    fs::remove_file(filler).unwrap();
    assert!(restored.downloads().retry_failed_work(restored_row.key));
    let done = wait_for(&restored, DownloadState::Completed);
    assert_eq!(
        fs::canonicalize(&done.open_destination).unwrap(),
        volume.join("73.png")
    );
    assert_eq!(fs::read(&done.open_destination).unwrap(), expected);
    assert_eq!(fs::read(&neighbor).unwrap(), b"preserve adjacent file");
    drop(restored);
    let reopened = MobileRuntime::open(paths).unwrap();
    assert_eq!(
        wait_for(&reopened, DownloadState::Completed).key,
        failed.key
    );
}
