mod common;
use nsh_core::{ImageData, picker::PickedFile};
use std::time::Duration;

#[test]
fn import_previews_the_flattened_menu_and_invalid_yaml_cannot_replace_it() {
    let root = tempfile::tempdir().unwrap();
    let mut app = common::start(root.path());
    app.wait_for_within("导航 · 搜索", Duration::from_secs(30))
        .unwrap();
    app.press("更多").unwrap();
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
    let mut app = common::start(root.path());
    app.wait_for_within("导航 · Weekly", Duration::from_secs(30))
        .unwrap();
    app.press("导航 · Weekly").unwrap();
    app.wait_for("登录以浏览作品").unwrap();
    app.back().unwrap();
    app.press("更多").unwrap();
    app.press("自定义导航").unwrap();
    app.press("还原默认布局").unwrap();
    app.wait_for("搜索").unwrap();
    app.press("保存导航").unwrap();
    app.wait_for("导航已保存").unwrap();
}
