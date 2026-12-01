mod common;
use nsh_core::{ImageData, picker::PickedFile};
use std::time::Duration;

#[test]
fn import_previews_the_flattened_menu_and_invalid_yaml_cannot_replace_it() {
    let root = tempfile::tempdir().unwrap();
    let mut app = common::start(root.path());
    app.wait_for_within("导航 · 搜索", Duration::from_secs(30))
        .unwrap();
    app.wait_for("id:nav-tab-Home").unwrap();
    app.wait_for("导航 · 下载").unwrap();
    app.press("id:nav-tab-More").unwrap();
    app.wait_for("id:more-accounts").unwrap();
    app.wait_for("id:more-ImageSearch").unwrap();
    app.press("自定义导航").unwrap();
    let sample=b"newTab: Home\nheader:\n  - folder: Work\n    icon: DesignIdeas\n    children:\n      - page: WorkRanking\n        title: Weekly\n      - page: Extensions\nfooter:\n  - page: Settings\n";
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "navigation_menu.yaml",
            "application/yaml",
            ImageData::new(sample.to_vec()),
        )]
    });
    app.press("导入导航 YAML").unwrap();
    app.wait_for("已跳过此移动端未提供的页面 · Extensions")
        .unwrap();
    app.wait_for("Weekly").unwrap();
    app.press("保存导航").unwrap();
    app.wait_for("导航已保存").unwrap();
    app.on_pick(|_| {
        vec![PickedFile::new(
            "invalid.yaml",
            "application/yaml",
            ImageData::new(b"header: [".to_vec()),
        )]
    });
    app.press("导入导航 YAML").unwrap();
    app.wait_for("id:navigation-error").unwrap();
    app.wait_for("Weekly").unwrap();
    drop(app);
    // A regular-width Android window lays out the rail and both split panes in NSH.
    let mut app = common::start_entry_on(root.path(), "../App.tsx", Some(nsh_core::platform::Os::Android));
    app.wait_for_within("导航 · Weekly", Duration::from_secs(30))
        .unwrap();
    app.press("导航 · Weekly").unwrap();
    app.wait_for("登录以浏览作品").unwrap();
    // A custom feed is the selected tab, so the bar stays directly reachable.
    app.wait_for("id:nav-tab-WorkRanking").unwrap();
    app.press("id:discovery-login").unwrap_or_else(|err| {
        let button = app.screen().layout("id:discovery-login");
        let bar = app.screen().layout("id:navigation-rail");
        panic!("{err}; login {button:?}, rail {bar:?}");
    });
    app.wait_for("使用浏览器登录 Pixiv").unwrap();
    app.back().unwrap();
    app.wait_for("登录以浏览作品").unwrap();
    app.back().unwrap();
    app.wait_for("id:home-guest").unwrap();
    app.press("更多").unwrap();
    app.wait_for("id:more-Home").unwrap();
    app.press("自定义导航").unwrap();
    app.press("还原默认布局").unwrap();
    app.wait_for("搜索").unwrap();
    app.press("保存导航").unwrap();
    app.wait_for("导航已保存").unwrap();
}
