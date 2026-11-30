mod common;

#[test]
fn guest_can_change_discovery_sources_and_return_from_login() {
    let profile = tempfile::tempdir().unwrap();
    let mut app = common::start(profile.path());
    app.set_environment("open popup menus in headless tests", |env| {
        env.os = nsh_core::platform::Os::Windows
    })
    .unwrap();
    app.wait_for("发现作品").unwrap();
    app.press("发现作品").unwrap();
    app.wait_for("登录以浏览作品").unwrap();
    app.press("作品来源").unwrap();
    app.choose_menu_item("关注新作").unwrap();
    app.wait_for("公开关注").unwrap();
    app.press("关注可见性").unwrap();
    app.choose_menu_item("私密关注").unwrap();
    app.wait_for("私密关注").unwrap();
    app.press("作品来源").unwrap();
    app.choose_menu_item("我的收藏").unwrap();
    app.wait_for("公开收藏").unwrap();
    app.press("收藏可见性 · 公开").unwrap();
    app.choose_menu_item("私密收藏").unwrap();
    app.wait_for("私密收藏").unwrap();
    app.press("收藏标签 · 全部标签").unwrap();
    app.choose_menu_item("未分类").unwrap();
    app.wait_for("未分类").unwrap();
    app.press("作品来源").unwrap();
    app.choose_menu_item("排行榜").unwrap();
    app.wait_for("应用日期").unwrap();
    app.press("榜单模式 · 日榜").unwrap();
    app.choose_menu_item("月榜").unwrap();
    app.wait_for("月榜").unwrap();
    app.press("设为此类型默认榜单").unwrap();
    app.press("作品类型").unwrap();
    app.choose_menu_item("小说").unwrap();
    app.wait_for("小说").unwrap();
    app.wait_for("日榜").unwrap();
    app.press("登录以浏览作品").unwrap();
    app.wait_for("使用 Refresh Token 登录").unwrap();
    app.back().unwrap();
    app.wait_for("小说").unwrap();
    app.wait_for("应用日期").unwrap();
    drop(app);
    let mut reopened = common::start(profile.path());
    reopened
        .set_environment("open popup menus", |env| {
            env.os = nsh_core::platform::Os::Windows
        })
        .unwrap();
    reopened.wait_for("发现作品").unwrap();
    reopened.press("发现作品").unwrap();
    reopened.wait_for("登录以浏览作品").unwrap();
    reopened.press("作品来源").unwrap();
    reopened.choose_menu_item("排行榜").unwrap();
    reopened.wait_for("月榜").unwrap();
    reopened.back().unwrap();
    reopened.press("推荐画师").unwrap();
    reopened.wait_for("登录以浏览此列表").unwrap();
    reopened.press("登录以浏览此列表").unwrap();
    reopened.wait_for("使用 Refresh Token 登录").unwrap();
    reopened.back().unwrap();
    reopened.wait_for("登录以浏览此列表").unwrap();
    reopened.back().unwrap();
    reopened.press("Pixiv 特辑").unwrap();
    reopened.wait_for("特辑分类 · 全部特辑").unwrap();
    reopened.press("特辑分类 · 全部特辑").unwrap();
    reopened.choose_menu_item("教程").unwrap();
    reopened.wait_for("特辑分类 · 教程").unwrap();
    reopened.wait_for("登录以浏览此列表").unwrap();
}
