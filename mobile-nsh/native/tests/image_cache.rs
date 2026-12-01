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
    let other = MobileRuntime::open(MobileDirectories {
        data: path("other/profile"),
        cache: path("other/cache"),
        downloads: path("other/downloads"),
    })
    .unwrap();
    other
        .storage()
        .history()
        .insert_search_history("other".into(), None, "2026-01-01".into())
        .unwrap();
    other
        .cache()
        .put("chapter-illustration".into(), vec![9])
        .unwrap();
    let other_history = other.storage().history();
    let other_cache = other.cache();
    drop(other);
    let runtime = MobileRuntime::open(directories.clone()).unwrap();
    let history = runtime.storage().history();
    history
        .insert_search_history("fixture".into(), None, "2026-01-01".into())
        .unwrap();
    history
        .add_or_replace_browse_history("42".into(), None, "illust:42".into(), "{}".into())
        .unwrap();
    let downloads = runtime.storage().download();
    downloads
        .add_or_replace_download_history(
            "1".into(),
            None,
            path("downloads/1.png"),
            0,
            None,
            None,
            "{}".into(),
        )
        .unwrap();
    downloads
        .add_or_replace_subscription_download_history(
            "2".into(),
            None,
            path("downloads/2.png"),
            0,
            None,
            None,
            12,
            "2".into(),
            "{}".into(),
        )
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
    app.set_environment("native cache menu", |e| {
        e.os = nsh_core::platform::Os::Windows
    })
    .unwrap();
    common::open_settings(&mut app);
    app.press("图片缓存").unwrap();
    app.wait_for("内存缓存 · 1 项").unwrap();
    app.on_dialog(|_| nsh_testing::DialogAnswer::Dismiss);
    app.press("清除搜索历史").unwrap();
    app.wait_for_gone("正在处理…", std::time::Duration::from_secs(5))
        .unwrap();
    assert_eq!(history.count_search_history().unwrap(), 1);
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("清除".into()));
    app.press("清除浏览历史").unwrap();
    app.wait_for("已清除所选历史记录").unwrap();
    assert_eq!(history.count_browse_history().unwrap(), 0);
    assert_eq!(history.count_search_history().unwrap(), 1);
    app.press("清除搜索历史").unwrap();
    app.wait_for("已清除所选历史记录").unwrap();
    assert_eq!(history.count_search_history().unwrap(), 0);
    assert_eq!(other_history.count_search_history().unwrap(), 1);
    app.on_dialog(|_| nsh_testing::DialogAnswer::Dismiss);
    app.press("清除下载历史").unwrap();
    app.wait_for_gone("正在处理…", std::time::Duration::from_secs(5))
        .unwrap();
    assert_eq!(downloads.count_download_history().unwrap(), 1);
    assert_eq!(downloads.count_subscription_download_history().unwrap(), 1);
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("清除".into()));
    app.press("清除下载历史").unwrap();
    app.wait_for("已清除所选历史记录").unwrap();
    assert_eq!(downloads.count_download_history().unwrap(), 0);
    assert_eq!(downloads.count_subscription_download_history().unwrap(), 0);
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
        other_cache.get("chapter-illustration".into()),
        Some(vec![9])
    );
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
