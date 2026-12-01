mod common;

use std::fs;

#[test]
fn a_failed_saved_login_leaves_the_guest_library_available() {
    let base = tempfile::tempdir().unwrap();
    let metadata =
        br#"{"active":null,"saved":[{"uid":31,"name":"First"},{"uid":42,"name":"Second"}]}"#;
    fs::write(base.path().join("mobile-accounts.json"), metadata).unwrap();
    let mut app = common::start_entry_on(base.path(), "../App.tsx", Some(nsh_core::platform::Os::Android));
    app.wait_for("id:home-ready").unwrap();
    app.wait_for("id:nav-tab-Search").unwrap();
    app.press("id:nav-tab-Search").unwrap();
    app.wait_for("登录以查看热门标签和联想").unwrap();
    app.type_text("id:search-words", "guest draft").unwrap();
    app.press("id:nav-tab-Home").unwrap();
    app.press("账号 · 本地访客").unwrap();
    app.wait_for("当前资料 · 本地访客").unwrap();
    app.wait_for("使用 Refresh Token 登录").unwrap();
    app.press("使用浏览器登录 Pixiv").unwrap();
    app.wait_for("此宿主未提供移动系统授权会话").unwrap();
    app.press("First · 31").unwrap();
    app.wait_for("此宿主未提供移动系统凭据存储").unwrap();
    app.wait_for("Second · 42").unwrap();
    app.back().unwrap();
    app.wait_for("id:home-ready").unwrap();
    // A rejected account switch must keep the active guest's mounted draft.
    app.press("id:nav-tab-Search").unwrap();
    app.press("搜索关键词").unwrap();
    app.wait_for("guest draft").unwrap();
    app.wait_for("登录以浏览作品").unwrap();
    assert_eq!(
        fs::read(base.path().join("mobile-accounts.json")).unwrap(),
        metadata
    );
    drop(app);

    // A temporarily unavailable credential store at startup must still allow
    // an explicit switch to the guest library without discarding saved users.
    let mut locked: serde_json::Value = serde_json::from_slice(metadata).unwrap();
    locked["active"] = 31.into();
    fs::write(base.path().join("mobile-accounts.json"), locked.to_string()).unwrap();
    let mut app = common::start(base.path());
    app.wait_for("重试").unwrap();
    app.press("账号 · 本地访客").unwrap();
    app.wait_for("当前资料 · First · 31").unwrap();
    app.press("复制我的 UID").unwrap();
    assert_eq!(app.screen().clipboard(), Some("31"));
    app.press("我的个人主页").unwrap();
    app.wait_for("UID · 31").unwrap();
    app.wait_for("此宿主未提供移动系统凭据存储").unwrap();
    app.back().unwrap();
    app.press("查看 AI 作品显示设置").unwrap();
    app.wait_for("此宿主未提供移动系统凭据存储").unwrap();
    app.press("使用本地访客资料").unwrap();
    app.wait_for("id:home-ready").unwrap();
    let stored: serde_json::Value =
        serde_json::from_slice(&fs::read(base.path().join("mobile-accounts.json")).unwrap())
            .unwrap();
    assert!(stored["active"].is_null());
    assert_eq!(stored["saved"], locked["saved"]);
}
