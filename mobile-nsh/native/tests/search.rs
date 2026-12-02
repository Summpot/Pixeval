mod common;
#[path = "common/presented_modal.rs"]
mod presented_modal;

use nsh_testing::Headless;
use presented_modal::PresentedModal;
use std::time::Duration;

fn dismiss_filters(app: &mut Headless, close: impl FnOnce(&mut Headless) -> Result<(), String>) {
    let filters = PresentedModal::capture(app, "id:search-filter-apply");
    close(app).unwrap();
    filters.wait_for_dismissal(app, Duration::from_secs(5));
}

#[test]
fn search_remembers_queries_and_default_type_and_opens_large_numeric_ids() {
    let profile = tempfile::tempdir().unwrap();
    let open = || {
        let mut app = common::start_entry_on(profile.path(), "../App.tsx", Some(nsh_core::platform::Os::Android));
        // The guest profile and its navigation entries load separately.
        app.wait_for("id:home-guest").unwrap();
        app.wait_for("id:nav-tab-Search").unwrap();
        app.set_environment("open popup menus", |env| {
            env.os = nsh_core::platform::Os::Windows
        })
        .unwrap();
        app.wait_for("id:nav-tab-Search").unwrap();
        app.press("id:nav-tab-Search").unwrap();
        app.wait_for("登录以查看热门标签和联想").unwrap();
        app
    };
    let mut app = open();
    app.type_text("id:search-words", "book").unwrap();
    app.press("搜索条件").unwrap();
    app.press("id:search-option-sort-popular_desc").unwrap();
    dismiss_filters(&mut app, |app| app.back());
    app.wait_for("搜索条件").unwrap();
    app.press("id:search-filter-trigger").unwrap();
    app.press("id:search-option-sort-popular_desc").unwrap();
    dismiss_filters(&mut app, |app| app.press("id:search-filter-apply"));
    app.wait_for("搜索条件 · 1").unwrap();
    app.press("搜索关键词").unwrap();
    app.wait_for("按人气排序需要 Pixiv Premium").unwrap();
    app.press("id:search-filter-trigger").unwrap();
    app.press("id:search-filter-reset").unwrap();
    dismiss_filters(&mut app, |app| app.press("id:search-filter-apply"));
    app.press("搜索关键词").unwrap();
    app.wait_for("book").unwrap();
    app.wait_for("登录以浏览作品").unwrap();
    app.back().unwrap();
    app.wait_for("搜索历史").unwrap();
    app.press("管理 · book").unwrap();
    app.choose_menu_item("置顶").unwrap();
    app.wait_for("置顶标签").unwrap();
    app.press("id:search-kind-user").unwrap();
    app.press("设为默认搜索类型").unwrap();
    app.wait_for("已保存默认搜索类型").unwrap();
    drop(app);
    let mut app = open();
    app.wait_for("id:search-kind-user").unwrap();
    app.wait_for("置顶标签").unwrap();
    app.press("管理 · book").unwrap();
    app.choose_menu_item("取消置顶").unwrap();
    app.wait_for("搜索历史").unwrap();
    app.press("管理 · book").unwrap();
    app.choose_menu_item("删除历史").unwrap();
    app.type_text("id:search-words", "9007199254740993")
        .unwrap();
    app.press("用户 ID 直达").unwrap();
    app.wait_for("ID · 9007199254740993").unwrap();
    app.wait_for("登录以查看此条目").unwrap();
    app.back().unwrap();
    app.press("id:search-kind-novel").unwrap();
    app.press("小说 ID 直达").unwrap();
    app.wait_for("ID · 9007199254740993").unwrap();
}
