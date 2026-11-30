mod common;

use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use std::fs;

#[test]
fn clearing_reader_images_preserves_profile_and_download_files() {
    let root = tempfile::tempdir().unwrap();
    let path = |name: &str| root.path().join(name).display().to_string();
    let directories = MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    };
    let runtime = MobileRuntime::open(directories.clone()).unwrap();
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
    app.set_environment("native cache menu", |e| {
        e.os = nsh_core::platform::Os::Windows
    })
    .unwrap();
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
    app.press("设置缓存上限").unwrap();
    app.choose_menu_item("64 MiB").unwrap();
    app.wait_for("新上限将在下次打开此资料时生效").unwrap();
    assert_eq!(runtime.preferences().image_cache_limit_mib, 64);
    assert_eq!(cache.stats().total_allocated_bytes, 1024 << 20);
    assert!(
        runtime
            .edit_preferences(|p| p.image_cache_limit_mib = 0)
            .is_err()
    );
    drop(app);
    drop(cache);
    drop(runtime);
    let reopened = MobileRuntime::open(directories).unwrap();
    assert_eq!(reopened.cache().stats().total_allocated_bytes, 64 << 20);
    assert_eq!(
        fs::metadata(root.path().join("cache/foyer_cache.bin"))
            .unwrap()
            .len(),
        64 << 20
    );
    for file in paths {
        assert_eq!(fs::read(root.path().join(file)).unwrap(), b"keep");
    }
}
