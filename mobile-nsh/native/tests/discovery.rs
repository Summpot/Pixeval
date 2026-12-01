mod common;

#[test]
fn appending_a_page_preserves_the_bookmark_confirmed_while_filtering_it() {
    use nsh_core::{
        geometry::Size,
        host_channel::ModuleFake,
        platform::{Idiom, Locale, Os},
        prelude::px,
    };
    use nsh_engine::{EngineConfig, HostCall};
    use nsh_testing::Headless;
    use serde_json::{Value, json};
    use std::{sync::mpsc, time::Duration};

    let dir = tempfile::tempdir().unwrap();
    let sets = vec![
        nsh_base::registry(),
        nsh_extra::registry(),
        pixeval_nsh::registry(),
    ];
    // Cargo runs integration tests in the package directory. The same test
    // executable can also replay an archived mobile-nsh/native directory.
    let app_entry = std::env::current_dir().unwrap().join("../App.tsx");
    let mut config = EngineConfig::new(nsh_testing::compile_tsx(app_entry, &sets).unwrap());
    config.ui_sets = sets;
    config.data_dir = Some(dir.path().to_owned());
    config.environment.os = Os::Android;
    config.environment.idiom = Idiom::Phone;
    config.environment.locale = Locale::parse("zh-Hans").unwrap();
    config.environment.locale_settings.languages =
        nsh_core::platform::Languages::parse(["zh-Hans"]).unwrap();

    let module = "pixeval/reader";
    for (method, result) in [
        (
            "MobileAccounts.list",
            json!({"activeUid":"42","accounts":[{"uid":"42","name":"Fixture"}]}),
        ),
        (
            "HomeCards.list",
            json!({"layout":{"cards":[]},"sources":[]}),
        ),
        ("Discovery.open", json!(1)),
        (
            "PixivLinks.detail",
            json!({"title":"First","summary":"","links":[],"tags":[],"stats":[],"tagTranslations":[],"bookmarked":false}),
        ),
        ("WorkActivity.isSaved", json!(false)),
    ] {
        config
            .host
            .fake_module_export(module, method, ModuleFake::Call(method.into()));
        config
            .host
            .handle_module_fake(method, move |call| call.resolve(result.clone()));
    }
    let (send, calls) = mpsc::channel::<HostCall>();
    for method in [
        "Discovery.next",
        "Discovery.filterWorks",
        "PixivRelations.read",
        "PixivRelations.update",
    ] {
        config
            .host
            .fake_module_export(module, method, ModuleFake::Call(method.into()));
        let send = send.clone();
        config
            .host
            .handle_module_fake(method, move |call| send.send(call).unwrap());
    }
    let timeout = Duration::from_secs(10);
    let receive = |method: &str, args: Value| {
        let call = calls
            .recv_timeout(timeout)
            .unwrap_or_else(|error| panic!("Waiting for {method}: {error}"));
        assert_eq!(call.name(), method);
        assert_eq!(call.data(), &args);
        call
    };
    let page = |id: &str, title: &str, exhausted: bool| {
        json!({
            "items":[{"kind":"artwork","id":id,"title":title,"author":"Artist","ratio":1,"published":"",
                "bookmarks":0,"pageCount":1,"animated":false,"isAi":false,"isR18":false,"bookmarked":false}],
            "exhausted":exhausted
        })
    };
    let filters = json!({"expression":"","blockedTags":[],"hidden":[]});
    let first = "id:work-card-artwork-71";
    let second = "id:work-card-artwork-72";
    let description = |app: &Headless, card| {
        app.screen()
            .accessibility_description(card)
            .unwrap()
            .unwrap()
    };
    let mut app = Headless::start(config).unwrap();
    app.set_viewport(Size::new(px(390.), px(844.))).unwrap();
    app.wait_for("id:nav-tab-WorkRecommended").unwrap();
    app.press("id:nav-tab-WorkRecommended").unwrap();
    receive("Discovery.next", json!(["42", 1])).resolve(page("71", "First", false));
    receive("Discovery.filterWorks", json!([1])).resolve(filters.clone());
    app.wait_for(first).unwrap();
    assert!(!description(&app, first).contains("已收藏"));

    // This short page naturally starts the next load. Its data has arrived,
    // but page() must still await filterWorks before publishing the merged list.
    receive("Discovery.next", json!(["42", 1])).resolve(page("72", "Second", true));
    let pending_filters = receive("Discovery.filterWorks", json!([1]));
    assert!(!app.shows(second));
    app.press(first).unwrap();
    app.wait_for("id:relation-bookmark").unwrap();
    assert!(!app.screen().accessibility_state("id:relation-bookmark").unwrap().selected);
    app.press("id:relation-bookmark").unwrap();
    let target = json!({"kind":"artwork","id":"71"});
    let relation = |active| json!({"active":active,"private":false,"tags":[]});
    receive("PixivRelations.read", json!(["42", target])).resolve(relation(false));
    app.wait_for("尚未收藏").unwrap();
    app.press("保存收藏").unwrap();
    receive(
        "PixivRelations.update",
        json!(["42", target, relation(true)]),
    )
    .resolve(Value::Null);
    receive("PixivRelations.read", json!(["42", target])).resolve(relation(true));
    app.wait_for_gone("保存收藏", timeout).unwrap();
    assert!(app.screen().accessibility_state("id:relation-bookmark").unwrap().selected);
    app.back().unwrap();
    app.wait_for(first).unwrap();
    assert!(description(&app, first).contains("已收藏"));
    assert!(!app.shows(second));

    pending_filters.resolve(filters);
    app.wait_for(second).unwrap();
    assert!(
        description(&app, first).contains("已收藏"),
        "A stale page replaced the confirmed bookmark"
    );
    assert!(!description(&app, second).contains("已收藏"));
}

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
    assert!(!app.shows("id:work-caption-artwork-101"));
    app.press("作品 101").unwrap();
    app.wait_for("已选 101").unwrap();
}

#[test]
fn online_work_grid_exposes_badges_selection_pull_to_refresh_and_end_pagination() {
    use nsh_core::geometry::{Point, Size};
    use nsh_core::prelude::px;

    let profile = tempfile::tempdir().unwrap();
    let mut app = common::start_entry_on(profile.path(), "../tests/fixtures/WorkGrid.tsx",
        Some(nsh_core::platform::Os::Android));
    app.set_viewport(Size::new(px(390.0), px(740.0))).unwrap();
    let first = "id:work-card-artwork-1";
    app.wait_for(first).unwrap();
    app.wait_for("id:work-caption-artwork-1").unwrap();
    app.wait_for("4P · GIF · AI").unwrap();
    app.press("id:fixture-select").unwrap();
    app.press(first).unwrap();
    assert!(app.screen().accessibility_state(first).unwrap().selected);
    app.wait_for("id:work-choice-artwork-1").unwrap();
    app.press("id:fixture-select").unwrap();
    app.drag(first, Point::new(px(0.0), px(480.0)), Default::default()).unwrap();
    app.wait_for("text:pages:0 refreshes:1").unwrap();
    app.scroll("id:online-work-grid", px(100000.0)).unwrap();
    app.wait_for("text:pages:1 refreshes:1").unwrap();
    app.scroll("id:online-work-grid", px(100000.0)).unwrap();
    app.wait_for("id:work-card-artwork-120").unwrap();
    app.wait_for("text:pages:1 refreshes:1").unwrap();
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
    app.press("id:discover-date").unwrap();
    app.type_text("id:discovery-date", "2024-01-02").unwrap();
    app.press("应用日期").unwrap();
    app.wait_for("2024-01-02").unwrap();
    app.press("榜单模式 · 日榜").unwrap();
    app.choose_menu_item("月榜").unwrap();
    app.wait_for("月榜").unwrap();
    app.press("设为此类型默认榜单").unwrap();
    app.press("id:discover-type-novel").unwrap();
    app.wait_for("小说").unwrap();
    app.wait_for("日榜").unwrap();
    app.press("登录以浏览作品").unwrap();
    app.wait_for("使用 Refresh Token 登录").unwrap();
    app.back().unwrap();
    app.wait_for("小说").unwrap();
    app.wait_for("id:discover-date").unwrap();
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
