mod common;

use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use serde_json::json;
use std::time::Duration;

#[test]
fn editing_and_removing_sources_preserves_queued_files_and_profile_preferences() {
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
    app.wait_for_within("订阅下载", Duration::from_secs(30))
        .unwrap();
    app.press("订阅下载").unwrap();
    app.wait_for("投稿 · 插画 · 900719925474099").unwrap();
    app.press("编辑来源").unwrap();
    app.type_text("id:subscription-target", "3").unwrap();
    app.press("保存订阅").unwrap();
    app.wait_for("投稿 · 插画 · 9007199254740993").unwrap();
    app.wait_for(&format!("已取消的订阅 · #{original}"))
        .unwrap();
    app.press(&format!("展开文件夹 {original}")).unwrap();
    app.wait_for("原文件夹作品 · 已完成 · 100%").unwrap();
    app.press("同步设置").unwrap();
    app.press("启用前台同步").unwrap();
    app.wait_for("前台同步间隔 · 1800 秒").unwrap();
    drop(app);
    let reopened = MobileRuntime::open(dirs).unwrap();
    let db = reopened.storage();
    let rows = db.get_all_subscriptions().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, 9007199254740993);
    assert!(reopened.preferences().subscription_sync_on_foreground);
    assert!(db.delete_subscription(rows[0].history_entry_id).unwrap());
    let folders = reopened
        .download_snapshot_with_subscriptions()
        .unwrap()
        .folders;
    assert_eq!(folders.len(), 1);
    assert_eq!(folders[0].completed_count, 1);
    assert_eq!(std::fs::read(dest).unwrap(), b"downloaded sample");
}
