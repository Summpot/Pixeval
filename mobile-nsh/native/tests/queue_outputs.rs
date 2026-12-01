mod common;
use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use serde_json::json;
use std::{fs, time::Duration};

#[test]
fn restored_tasks_cannot_remove_shared_or_out_of_library_files() {
    let _profile = common::exclusive_runtime();
    let root = tempfile::tempdir().unwrap();
    let path = |name: &str| root.path().join(name).display().to_string();
    let dirs = MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    };
    let runtime = MobileRuntime::open(dirs.clone()).unwrap();
    let storage = runtime.storage().download();
    let output = path("downloads/42.png");
    let outside = path("outside.png");
    let unrelated = path("downloads/unrelated.png");
    for file in [&output, &outside, &unrelated] {
        fs::write(file, b"retain").unwrap();
    }
    for (id, dest) in [
        (42, output.clone()),
        (43, format!("{}/./42.png", dirs.downloads)),
        (44, outside.clone()),
    ] {
        storage.add_or_replace_download_history(id.to_string(),Some("Mako.Model.Illustration".into()),dest,7,Some("Original".into()),None,
            json!({"id":id,"title":id.to_string(),"image_urls":{},"create_date":"2024-01-01T00:00:00Z","user":{"id":9,"name":"author","account":"artist"},"page_count":1,"meta_single_page":{"original_image_url":"https://example.invalid/42.png"}}).to_string()).unwrap();
    }
    drop(runtime);
    let runtime = MobileRuntime::open(dirs.clone()).unwrap();
    let manager = runtime.downloads();
    let library = std::path::Path::new(&dirs.downloads);
    let items = manager.current_page_snapshot().ordinary_items;
    assert_eq!(items.len(), 3);
    for item in items {
        let paths = manager.completed_output_files(&item.key, library).unwrap();
        assert!(!manager.reset_work_in_library(item.key.clone(), library));
        if item.title == "44" {
            assert!(paths.is_empty());
        } else {
            assert_eq!(paths, vec![fs::canonicalize(&output).unwrap()]);
        }
        for file in [&output, &outside, &unrelated] {
            assert!(
                manager
                    .delete_completed_output(&item.key, library, std::path::Path::new(file))
                    .is_err()
            );
            assert_eq!(fs::read(file).unwrap(), b"retain");
        }
    }
}

#[test]
fn deleting_one_confirmed_output_preserves_the_shared_copy_other_files_and_history() {
    let _profile = common::exclusive_runtime();
    let root = tempfile::tempdir().unwrap();
    let path = |name: &str| root.path().join(name).display().to_string();
    let runtime = MobileRuntime::open(MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    })
    .unwrap();
    let history = runtime.storage().download();
    let output = path("downloads/42.png");
    let other = path("downloads/keep.png");
    fs::write(&output, b"published bytes").unwrap();
    fs::write(&other, b"unrelated").unwrap();
    history.add_or_replace_download_history("42".into(),Some("Mako.Model.Illustration".into()),output.clone(),7,Some("Original".into()),None,
        json!({"id":42,"title":"已下载","image_urls":{},"create_date":"2024-01-01T00:00:00Z","user":{"id":9,"name":"作者","account":"artist"},"page_count":1,"meta_single_page":{"original_image_url":"https://example.invalid/42.png"}}).to_string()).unwrap();
    drop(runtime);
    let mut app = common::start(root.path());
    app.call_fake(
        "nsh-extra/share",
        "answer",
        &[json!({"action":"dismissed"})],
    )
    .unwrap();
    app.set_environment("native popup menus", |e| {
        e.os = nsh_core::platform::Os::Windows
    })
    .unwrap();
    common::open_downloads(&mut app);
    app.press("id:library-ordinary-queue").unwrap();
    app.wait_for("已下载").unwrap();
    app.press("《已下载》的更多操作").unwrap();
    app.choose_menu_item("查看下载文件").unwrap();
    app.wait_for("id:queue-output-42-0").unwrap();
    app.press("42.png").unwrap();
    app.wait_for("分享下载文件").unwrap();
    app.press("分享下载文件").unwrap();
    app.wait_for_within("分享下载文件", Duration::from_secs(30))
        .unwrap();
    let shared = app.call_fake("nsh-extra/share", "shares", &[]).unwrap();
    let file = std::path::Path::new(shared[0]["files"][0].as_str().unwrap());
    assert_eq!(fs::read(file).unwrap(), b"published bytes");
    app.on_dialog(|_| nsh_testing::DialogAnswer::Dismiss);
    app.press("删除所选文件").unwrap();
    assert_eq!(fs::read(&output).unwrap(), b"published bytes");
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("删除文件".into()));
    app.press("删除所选文件").unwrap();
    app.wait_for("此任务没有可用的本地文件").unwrap();
    assert!(!app.screen().matches("id:queue-output-42-0").unwrap());
    app.wait_for("id:queue-state-42-completed").unwrap();
    assert!(!std::path::Path::new(&output).exists());
    assert_eq!(fs::read(other).unwrap(), b"unrelated");
    assert_eq!(fs::read(file).unwrap(), b"published bytes");
    assert_eq!(history.count_download_history().unwrap(), 1);
    app.press("《已下载》的更多操作").unwrap();
    app.choose_menu_item("查看原作品").unwrap();
    app.wait_for("登录以查看此条目").unwrap();
}
