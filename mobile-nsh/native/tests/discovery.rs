mod common;

#[test]
fn online_work_grid_appends_sorts_and_preserves_the_visible_work_on_resize() {
    use nsh_core::{geometry::Size, prelude::px};
    let profile = tempfile::tempdir().unwrap();
    let mut app = common::start_entry_on(profile.path(), "../tests/fixtures/WorkGrid.tsx",
        Some(nsh_core::platform::Os::Windows));
    app.set_viewport(Size::new(px(390.0), px(740.0))).unwrap();
    app.wait_for("作品 1").unwrap();
    let bounds = |app: &nsh_testing::Headless, name: &str| {
        app.screen().layout(name).unwrap().unwrap().bounds
    };
    assert_eq!(
        bounds(&app, "作品 1").size.height,
        bounds(&app, "作品 2").size.height
    );
    app.press("布局 · 网格").unwrap();
    app.choose_menu_item("瀑布流").unwrap();
    app.wait_for("布局 · 瀑布流").unwrap();
    assert!(bounds(&app, "作品 1").size.height < bounds(&app, "作品 2").size.height);
    app.scroll("id:online-work-grid", px(2400.0)).unwrap();
    let visible = (1..100)
        .filter_map(|id| {
            let label = format!("作品 {id}");
            app.screen()
                .layout(&label)
                .ok()
                .flatten()
                .filter(|v| !v.clipped)
                .map(|_| label)
        })
        .next()
        .unwrap();
    let old = bounds(&app, &visible);
    app.press("追加一件").unwrap();
    app.wait_for(&visible).unwrap();
    assert_eq!(bounds(&app, &visible), old);
    app.set_viewport(Size::new(px(820.0), px(390.0))).unwrap();
    app.wait_for(&visible).unwrap();
    app.press("显示密度 · 标准").unwrap();
    app.choose_menu_item("紧凑").unwrap();
    app.wait_for("显示密度 · 紧凑").unwrap();
    app.press("本地排序 · 来源顺序").unwrap();
    app.choose_menu_item("收藏数降序").unwrap();
    app.wait_for("本地排序 · 收藏数降序").unwrap();
    app.scroll("id:online-work-grid", px(-100000.0)).unwrap();
    app.wait_for("作品 101").unwrap();
    app.press("作品 101").unwrap();
    app.wait_for("已选 101").unwrap();
}

#[test]
fn guest_can_change_discovery_sources_and_return_from_login() {
    let profile = tempfile::tempdir().unwrap();
    let mut app = common::start(profile.path());
    app.set_environment("open popup menus in headless tests", |env| {
        env.os = nsh_core::platform::Os::Windows
    })
    .unwrap();
    app.wait_for("id:nav-tab-WorkRecommended").unwrap();
    app.press("id:nav-tab-WorkRecommended").unwrap();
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
    reopened.wait_for("id:nav-tab-WorkRecommended").unwrap();
    reopened.press("id:nav-tab-WorkRecommended").unwrap();
    reopened.wait_for("登录以浏览作品").unwrap();
    reopened.press("作品来源").unwrap();
    reopened.choose_menu_item("排行榜").unwrap();
    reopened.wait_for("月榜").unwrap();
    reopened.back().unwrap();
    reopened.press("id:nav-tab-More").unwrap();
    reopened.press("id:more-UserRecommended").unwrap();
    reopened.wait_for("登录以浏览此列表").unwrap();
    reopened.press("登录以浏览此列表").unwrap();
    reopened.wait_for("使用 Refresh Token 登录").unwrap();
    reopened.back().unwrap();
    reopened.wait_for("登录以浏览此列表").unwrap();
    reopened.back().unwrap();
    reopened.press("id:more-Spotlight").unwrap();
    reopened.wait_for("特辑分类 · 全部特辑").unwrap();
    reopened.press("特辑分类 · 全部特辑").unwrap();
    reopened.choose_menu_item("教程").unwrap();
    reopened.wait_for("特辑分类 · 教程").unwrap();
    reopened.wait_for("登录以浏览此列表").unwrap();
}
