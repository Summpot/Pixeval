mod common;

use nsh_core::{geometry::Size, platform::Os, prelude::px};
use std::time::Duration;

#[test]
fn tablet_back_closes_login_then_detail_then_search() {
    let profile = tempfile::tempdir().unwrap();
    let mut app = common::start_entry_on(profile.path(), "../App.tsx", Some(Os::Android));
    app.set_viewport(Size::new(px(1180.0), px(820.0))).unwrap();
    let id = "9007199254740993";
    let title = "ID · 9007199254740993";
    let timeout = Duration::from_secs(3);

    app.wait_for("id:navigation-rail").unwrap();
    app.wait_for("id:nav-tab-Search").unwrap();
    app.press("id:nav-tab-Search").unwrap();
    app.wait_for("选择作品查看详情").unwrap();
    app.press("id:search-kind-user").unwrap();
    app.type_text("id:search-words", id).unwrap();
    app.press("id:search-direct").unwrap();
    app.wait_for(title).unwrap();
    app.wait_for("用户 ID 直达").unwrap();
    app.press("id:detail-login").unwrap();
    app.wait_for("当前资料 · 本地访客").unwrap();
    app.back().unwrap();
    app.wait_for_gone("当前资料 · 本地访客", timeout).unwrap();
    app.wait_for(title).unwrap();
    app.wait_for("id:detail-login").unwrap();

    app.back().unwrap();
    app.wait_for("选择作品查看详情").unwrap();
    app.wait_for_gone(title, timeout).unwrap();
    app.wait_for("用户 ID 直达").unwrap();
    app.wait_for(id).unwrap();
    app.back().unwrap();
    app.wait_for("id:home-guest").unwrap();
}
