mod common;

use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use serde_json::json;
use std::fs;

#[test]
fn batch_controls_apply_only_to_visible_selected_and_eligible_downloads() {
    let root = tempfile::tempdir().unwrap();
    let path = |name: &str| root.path().join(name).display().to_string();
    let directories = MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    };
    let runtime = MobileRuntime::open(directories).unwrap();
    let history = runtime.storage().download();
    for (id, title, state) in [(11, "Pair A", 3), (12, "Pair B", 7), (13, "Other", 3)] {
        let destination = path(&format!("downloads/{id}.png"));
        if state == 7 {
            fs::write(&destination, b"retained artwork").unwrap();
        }
        history.add_or_replace_download_history(
            id.to_string(), Some("Mako.Model.Illustration".into()), destination, state,
            Some("Original".into()), None,
            json!({"id":id,"title":title,"image_urls":{},"create_date":"2024-01-01T00:00:00Z",
                "user":{"id":9,"name":"Artist","account":"artist"},"page_count":1,
                "meta_single_page":{"original_image_url":format!("https://example.invalid/{id}.png")}}).to_string()
        ).unwrap();
    }
    drop(runtime);
    let mut app = common::start(root.path());
    app.set_environment("use headless popup menu", |env| {
        env.os = nsh_core::platform::Os::Windows
    })
    .unwrap();
    common::open_downloads(&mut app);
    app.press("id:library-ordinary-queue").unwrap();
    app.wait_for("Pair A").unwrap();
    app.press("id:queue-multi").unwrap();
    app.press("全选").unwrap();
    app.wait_for("已选 3 项").unwrap();
    app.type_text("id:queue-search", "Pair").unwrap();
    app.wait_for("已选 0 项").unwrap();
    app.press("id:queue-select-11").unwrap();
    app.wait_for("已选 1 项").unwrap();
    app.press("反选").unwrap();
    app.press("批量操作").unwrap();
    app.choose_menu_item("重试所选").unwrap();
    app.wait_for("已处理 0 项，跳过 1 项").unwrap();
    assert_eq!(
        fs::read(path("downloads/12.png")).unwrap(),
        b"retained artwork"
    );

    app.press("全选").unwrap();
    app.press("批量操作").unwrap();
    app.choose_menu_item("取消所选下载").unwrap();
    app.wait_for("已处理 1 项，跳过 1 项").unwrap();
    app.press("全选").unwrap();
    app.press("id:queue-filter-completed").unwrap();
    app.wait_for("id:queue-state-12-completed").unwrap();
    assert!(!app.screen().matches("id:queue-task-11").unwrap());
    app.wait_for("已选 0 项").unwrap();
    app.press("全选").unwrap();
    app.wait_for("已选 1 项").unwrap();
    app.on_dialog(|_| nsh_testing::DialogAnswer::Dismiss);
    app.press("批量操作").unwrap();
    app.choose_menu_item("移除所选记录").unwrap();
    assert_eq!(history.count_download_history().unwrap(), 3);
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("移除记录".into()));
    app.press("批量操作").unwrap();
    app.choose_menu_item("移除所选记录").unwrap();
    app.wait_for("已处理 1 项，跳过 0 项").unwrap();
    app.wait_for("没有符合条件的下载任务").unwrap();
    assert_eq!(history.count_download_history().unwrap(), 2);
    assert_eq!(
        fs::read(path("downloads/12.png")).unwrap(),
        b"retained artwork"
    );
    assert_eq!(
        history
            .get_download_history_by_destination(path("downloads/13.png"))
            .unwrap()
            .unwrap()
            .state,
        3
    );
}
