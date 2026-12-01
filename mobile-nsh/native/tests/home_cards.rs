mod common;
use nsh_core::{ImageData, picker::PickedFile};

#[test]
fn cards_reflow_in_reading_order_across_phone_and_tablet_sizes() {
    use nsh_core::{geometry::Size, prelude::px};
    let _guard = common::exclusive_runtime();
    let root = tempfile::tempdir().unwrap();
    let mut app = common::start(root.path());
    app.set_viewport(Size::new(px(390.0), px(844.0))).unwrap();
    app.wait_for("id:home-welcome").unwrap();
    for tile in ["home-download", "home-local-feed", "home-illustrations", "home-books"] {
        app.wait_for(&format!("id:{tile}")).unwrap();
    }
    app.press("id:home-edit").unwrap();
    app.wait_for("id:home-layout-preview").unwrap();
    app.press("id:home-layout-preview").unwrap();
    app.wait_for("登录后可加载卡片预览").unwrap();
    app.wait_for("id:home-preview-2").unwrap();
    let arrange = |app: &mut nsh_testing::Headless, width, height| {
        app.set_viewport(Size::new(px(width), px(height))).unwrap();
        app.idle(std::time::Duration::from_millis(120)).unwrap();
        [0, 1, 2].map(|i| app.screen().layout(&format!("id:home-preview-{i}")).unwrap().unwrap().bounds)
    };
    for (width, height) in [(390.0, 844.0), (844.0, 390.0)] {
        let [a,b,c] = arrange(&mut app, width, height);
        assert_eq!(a.origin.x, b.origin.x);
        assert_eq!(b.origin.x, c.origin.x);
        assert!(a.origin.y < b.origin.y && b.origin.y < c.origin.y);
    }
    let [a,b,c] = arrange(&mut app, 768.0, 1024.0);
    assert_eq!(a.origin.y, b.origin.y);
    assert!(a.origin.x < b.origin.x && a.origin.y < c.origin.y);
    assert_eq!(a.origin.x, c.origin.x);
    let [a,b,c] = arrange(&mut app, 1180.0, 820.0);
    assert!(a.origin.x < b.origin.x && b.origin.x < c.origin.x);
    assert_eq!(a.origin.y, c.origin.y);
    assert_eq!(a.size.width, c.size.width);
}

#[test]
fn desktop_cards_keep_parameters_and_order_after_edit_and_reopen() {
    let _guard = common::exclusive_runtime();
    let root = tempfile::tempdir().unwrap();
    let mut app = common::start(root.path());
    app.set_environment("use native test menus", |e| {
        e.os = nsh_core::platform::Os::Windows
    })
    .unwrap();
    app.wait_for("id:home-edit").unwrap();
    app.press("id:home-edit").unwrap();
    app.wait_for("导入首页 YAML").unwrap();
    let yaml = "- SourceKind: SingleImage\n  EntryId: 9007199254740993\n  Row: 4\n- SourceKind: WorkSearch\n  SearchText: watercolor\n- SourceKind: DesktopOnly\n";
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "home_page_cards.yaml",
            "application/yaml",
            ImageData::new(yaml.as_bytes().to_vec()),
        )]
    });
    app.press("导入首页 YAML").unwrap();
    app.wait_for("第 3 张卡片已跳过未知来源 · DesktopOnly")
        .unwrap();
    app.press("指定插画").unwrap();
    app.choose_menu_item("上移").unwrap();
    app.press("作品搜索").unwrap();
    app.choose_menu_item("编辑参数").unwrap();
    app.type_text("id:home-search", "花火").unwrap();
    app.press("完成参数编辑").unwrap();
    app.press("保存首页卡片").unwrap();
    app.wait_for("首页卡片已保存").unwrap();
    let read =
        || std::fs::read_to_string(root.path().join("profile/home_page_cards.yaml")).unwrap();
    let previous = read();
    let cards = pixeval_config::parse_home_page_cards_yaml(previous.clone()).unwrap();
    assert_eq!(cards[0].entry_id, 9_007_199_254_740_993);
    assert!(cards[0].row < cards[1].row);
    assert!(cards[1].search_text.as_deref().unwrap().contains("花火"));
    app.on_pick(|_| {
        vec![PickedFile::new(
            "invalid.yaml",
            "application/yaml",
            ImageData::new(b"[".to_vec()),
        )]
    });
    app.press("导入首页 YAML").unwrap();
    app.wait_for("id:home-notice").unwrap();
    assert_eq!(read(), previous);
    drop(app);
    let mut reopened = common::start(root.path());
    reopened.wait_for("id:home-edit").unwrap();
    reopened.press("id:home-edit").unwrap();
    reopened.wait_for("id:home-layout-preview").unwrap();
    reopened.press("id:home-layout-preview").unwrap();
    reopened.wait_for("指定插画").unwrap();
    reopened.press("查看全部 · 作品搜索").unwrap();
    reopened.wait_for("登录以浏览作品").unwrap();
}
