mod common;

#[test]
fn invalid_links_stay_on_the_form_and_guest_login_preserves_the_destination() {
    let profile = tempfile::tempdir().unwrap();
    let mut app = common::start(profile.path());
    app.wait_for("打开 Pixiv 链接").unwrap();
    app.press("打开 Pixiv 链接").unwrap();
    app.type_text("id:pixiv-link", "https://example.org/artworks/9")
        .unwrap();
    app.press("打开链接").unwrap();
    app.wait_for("无法识别此 Pixiv 作品、用户或系列链接")
        .unwrap();
    app.back().unwrap();
    app.wait_for("打开 Pixiv 链接").unwrap();
    app.press("打开 Pixiv 链接").unwrap();
    app.wait_for("打开链接").unwrap();
    let mut paste = nsh_core::PasteEvent::default();
    paste.text = "https://www.pixiv.net/novel/series/91".into();
    app.paste("id:pixiv-link", &paste).unwrap();
    app.press("打开链接").unwrap();
    app.wait_for("ID · 91").unwrap();
    app.press("登录以查看此条目").unwrap();
    app.wait_for("使用 Refresh Token 登录").unwrap();
    app.back().unwrap();
    app.wait_for("ID · 91").unwrap();
    app.back().unwrap();
    app.wait_for("打开链接").unwrap();
}
