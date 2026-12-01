mod common;

use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use serde_json::json;

#[test]
fn confirmed_group_actions_keep_finished_outputs_and_other_folders() {
    let _profile = common::exclusive_runtime();
    let root = tempfile::tempdir().unwrap();
    let path = |name: &str| root.path().join(name).display().to_string();
    let rt = MobileRuntime::open(MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    })
    .unwrap();
    let storage = rt.storage();
    let first = storage.save_subscription_source(None, 41, 1, 0).unwrap();
    let other = storage.save_subscription_source(None, 42, 1, 0).unwrap();
    for (id, folder, state) in [
        (101, first, 3),
        (102, first, 3),
        (103, first, 7),
        (104, other, 3),
    ] {
        let file = path(&format!("downloads/{id}.png"));
        if state == 7 {
            std::fs::write(&file, b"completed fixture").unwrap();
        }
        storage.download().add_or_replace_subscription_download_history(id.to_string(),Some("Mako.Model.Illustration".into()),file,state,Some("Original".into()),None,folder,id.to_string(),
            json!({"id":id,"title":format!("Fixture {id}"),"type":"illust","image_urls":{},"create_date":"2024-01-01T00:00:00Z","user":{"id":9,"name":"artist","account":"artist"},"page_count":1,"meta_single_page":{"original_image_url":"https://example.invalid/image.png"}}).to_string()).unwrap();
    }
    drop(storage);
    drop(rt);
    let mut app = common::start(root.path());
    app.set_environment("native menu", |e| e.os = nsh_core::platform::Os::Windows)
        .unwrap();
    common::open_downloads(&mut app);
    app.press("订阅下载").unwrap();
    app.wait_for("展开文件夹 41").unwrap();
    app.press("展开文件夹 41").unwrap();
    app.wait_for("Fixture 101 · 已暂停 · 100%").unwrap();
    app.on_dialog(|_| nsh_testing::DialogAnswer::Dismiss);
    app.press("文件夹下载操作").unwrap();
    app.choose_menu_item("取消整组下载").unwrap();
    app.wait_for("Fixture 101 · 已暂停 · 100%").unwrap();
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("取消整组下载".into()));
    app.press("文件夹下载操作").unwrap();
    app.choose_menu_item("取消整组下载").unwrap();
    app.wait_for("已处理 2 项，跳过 0 项").unwrap();
    app.wait_for("Fixture 102 · 已取消 · 0%").unwrap();
    app.on_dialog(|_| nsh_testing::DialogAnswer::Dismiss);
    app.press("文件夹下载操作").unwrap();
    app.choose_menu_item("重置整组下载").unwrap();
    app.press("展开文件夹 42").unwrap();
    app.wait_for("Fixture 104 · 已暂停 · 100%").unwrap();
    assert_eq!(
        std::fs::read(path("downloads/103.png")).unwrap(),
        b"completed fixture"
    );
}

#[test]
fn editing_and_removing_sources_preserves_queued_files_and_profile_preferences() {
    let _profile = common::exclusive_runtime();
    let root = tempfile::tempdir().unwrap();
    let path = |name: &str| root.path().join(name).display().to_string();
    let dirs = MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    };
    let runtime = MobileRuntime::open(dirs.clone()).unwrap();
    let db = runtime.storage();
    let original = db
        .save_subscription_source(None, 900719925474099, 1, 0)
        .unwrap();
    let dest = path("downloads/99.png");
    std::fs::write(&dest, b"downloaded sample").unwrap();
    db.download().add_or_replace_subscription_download_history("99".into(),Some("Mako.Model.Illustration".into()),dest.clone(),7,Some("Original".into()),None,original,"99".into(),
        json!({"id":99,"title":"原文件夹作品","type":"illust","user":{"id":42,"name":"作者","account":"artist"},"image_urls":{},"create_date":"2025-01-01T00:00:00Z","page_count":1}).to_string()).unwrap();
    drop(db);
    drop(runtime);
    let mut app = common::start(root.path());
    common::open_downloads(&mut app);
    app.press("订阅下载").unwrap();
    app.wait_for("投稿 · 插画 · 900719925474099").unwrap();
    app.press("展开文件夹 900719925474099").unwrap();
    app.press("编辑来源").unwrap();
    app.type_text("id:subscription-target", "3").unwrap();
    app.press("保存订阅").unwrap();
    app.wait_for("投稿 · 插画 · 9007199254740993").unwrap();
    app.wait_for(&format!("已取消的订阅 · #{original}"))
        .unwrap();
    // Editing an expanded source leaves that folder open when its downloads are retained.
    app.wait_for("原文件夹作品 · 已完成 · 100%").unwrap();
    app.press(&format!("展开文件夹 {original}")).unwrap();
    app.wait_for_gone("原文件夹作品 · 已完成 · 100%", std::time::Duration::from_secs(3)).unwrap();
    app.press(&format!("展开文件夹 {original}")).unwrap();
    app.wait_for("原文件夹作品 · 已完成 · 100%").unwrap();
    app.press("同步设置").unwrap();
    app.press("id:subscription-foreground").unwrap();
    app.press("id:subscription-settings-apply").unwrap();
    app.wait_for("前台同步间隔 · 1800 秒").unwrap();
    drop(app);
    let reopened = MobileRuntime::open(dirs).unwrap();
    let db = reopened.storage();
    let rows = db.get_all_subscriptions().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, 9007199254740993);
    assert!(reopened.preferences().subscription_sync_on_foreground);
    assert!(!reopened.preferences().subscription_sync_in_background);
    assert!(db.delete_subscription(rows[0].history_entry_id).unwrap());
    let folders = reopened
        .download_snapshot_with_subscriptions()
        .unwrap()
        .folders;
    assert_eq!(folders.len(), 1);
    assert_eq!(folders[0].completed_count, 1);
    assert_eq!(std::fs::read(dest).unwrap(), b"downloaded sample");
}
