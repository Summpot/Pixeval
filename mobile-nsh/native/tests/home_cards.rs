mod common;
use nsh_core::{ImageData, picker::PickedFile};

#[test]
fn desktop_cards_keep_parameters_and_order_after_edit_and_reopen() {
    let root = tempfile::tempdir().unwrap();
    let mut app = common::start(root.path());
    app.set_environment("use native test menus", |e| {
        e.os = nsh_core::platform::Os::Windows
    })
    .unwrap();
    app.wait_for("首页卡片").unwrap();
    app.press("首页卡片").unwrap();
    app.wait_for("推荐作品").unwrap();
    app.press("编辑首页卡片").unwrap();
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
    reopened.wait_for("首页卡片").unwrap();
    reopened.press("首页卡片").unwrap();
    reopened.wait_for("指定插画").unwrap();
    reopened.press("作品搜索").unwrap();
    reopened.wait_for("登录以浏览作品").unwrap();
}
