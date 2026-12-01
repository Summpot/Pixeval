mod common;

#[test]
fn policies_preview_real_paths_and_invalid_edits_do_not_replace_the_saved_profile() {
    let profile = tempfile::tempdir().unwrap();
    let open = || {
        let mut app = common::start(profile.path());
        app.set_environment("native popup menus", |env| {
            env.os = nsh_core::platform::Os::Windows
        })
        .unwrap();
        common::open_downloads(&mut app);
        app.press("id:library-ordinary-queue").unwrap();
        app.wait_for("下载设置").unwrap();
        app.press("下载设置").unwrap();
        app.wait_for("预览四类路径").unwrap();
        app
    };
    let mut app = open();
    let checked = |app: &nsh_testing::Headless| {
        app.screen().accessibility(Some("role:switch[覆盖已有文件]")).unwrap().unwrap().checked
    };
    assert_eq!(checked(&app), Some(nsh_core::Checked::False));
    app.press("id:download-overwrite").unwrap();
    assert_eq!(checked(&app), Some(nsh_core::Checked::True));
    app.press("漫画格式 · 逐页原图").unwrap();
    app.choose_menu_item("CBZ").unwrap();
    app.press("小说格式 · TXT").unwrap();
    app.choose_menu_item("EPUB").unwrap();
    app.press("Ugoira 格式 · 原始帧与时序").unwrap();
    app.choose_menu_item("GIF").unwrap();
    app.press("预览四类路径").unwrap();
    for sample in [
        "插画 · 123.jpg",
        "漫画 · 234.cbz",
        "Ugoira · 345.gif",
        "小说 · 456.epub",
    ] {
        app.wait_for(sample).unwrap();
    }
    app.press("保存下载设置").unwrap();
    app.wait_for("已保存下载设置").unwrap();
    app.type_text("id:download-pattern", "@{missing}").unwrap();
    app.press("保存下载设置").unwrap();
    app.wait_for("id:download-settings-notice").unwrap();
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|text| text.contains("未知宏名称"))
    );
    drop(app);
    let mut app = open();
    assert_eq!(checked(&app), Some(nsh_core::Checked::True));
    app.wait_for("漫画格式 · CBZ").unwrap();
    app.press("预览四类路径").unwrap();
    app.wait_for("小说 · 456.epub").unwrap();
}
