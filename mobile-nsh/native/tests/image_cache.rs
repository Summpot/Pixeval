mod common;

use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use std::fs;

#[test]
fn clearing_reader_images_preserves_profile_and_download_files() {
    let root = tempfile::tempdir().unwrap();
    let path = |name: &str| root.path().join(name).display().to_string();
    let runtime = MobileRuntime::open(MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    })
    .unwrap();
    let cache = runtime.cache();
    cache
        .put("chapter-illustration".into(), vec![1, 2, 3])
        .unwrap();
    runtime
        .storage()
        .set_mobile_refresh_token(Some("fixture".into()))
        .unwrap();
    let paths = [
        "downloads/1.png",
        "downloads/2.png.pixevaldownloading",
        "cache/shared-pages/current.png",
    ];
    for file in paths {
        let file = root.path().join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, b"keep").unwrap();
    }

    let mut app = common::start(root.path());
    app.wait_for("图片缓存").unwrap();
    app.press("图片缓存").unwrap();
    app.wait_for("内存缓存 · 1 项").unwrap();
    app.on_dialog(|_| nsh_testing::DialogAnswer::Dismiss);
    app.press("清理图片缓存").unwrap();
    app.wait_for_gone("正在处理…", std::time::Duration::from_secs(5))
        .unwrap();
    app.wait_for("内存缓存 · 1 项").unwrap();
    assert_eq!(
        cache.get("chapter-illustration".into()),
        Some(vec![1, 2, 3])
    );
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("清理".into()));
    app.press("清理图片缓存").unwrap();
    app.wait_for_within("已清理图片缓存", std::time::Duration::from_secs(30))
        .unwrap();
    app.wait_for("内存缓存 · 0 项").unwrap();
    assert!(cache.get("chapter-illustration".into()).is_none());
    assert_eq!(
        runtime
            .storage()
            .get_mobile_refresh_token()
            .unwrap()
            .as_deref(),
        Some("fixture")
    );
    for file in paths {
        assert_eq!(fs::read(root.path().join(file)).unwrap(), b"keep");
    }
}
