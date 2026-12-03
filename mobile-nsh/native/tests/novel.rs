mod common;
use common::start;
use nsh_core::{EventKind, EventPayload, ImageData, PayloadValue, picker::PickedFile};
use nsh_testing::Headless;
use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use sha2::{Digest, Sha256};
use std::io::Cursor;

fn enlarge_font(app: &mut Headless) {
    let thumb = app
        .screen()
        .id("id:novel-range-size >> role:adjustable")
        .unwrap();
    app.engine().control().dispatch_event(
        thumb,
        EventKind::AccessibilityAction,
        EventPayload::Map(vec![("actionName", PayloadValue::Str("increment".into()))]),
    );
    app.wait_for("20").unwrap();
}

fn select_novel(app: &mut Headless, bytes: ImageData) {
    common::open_downloads(app);
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "export.epub",
            "application/epub+zip",
            bytes.clone(),
        )]
    });
    app.press("选择小说文件").unwrap();
}

#[test]
fn series_and_list_navigation_preserve_source_account_work_id_and_offline_mode() {
    let root = tempfile::tempdir().unwrap();
    let mut app = common::start_entry(root.path(), "../tests/fixtures/NovelNeighbours.tsx");
    app.wait_for("切换前后篇").unwrap();
    app.press("切换前后篇").unwrap();
    app.wait_for("系列下一篇 · 不可阅读").unwrap();
    app.press("关闭").unwrap();
    app.wait_for_gone("列表下一篇 · 夜", std::time::Duration::from_secs(3)).unwrap();
    app.wait_for("未切换").unwrap();
    app.press("切换前后篇").unwrap();
    app.press("列表下一篇 · 夜").unwrap();
    app.wait_for("37/9007199254740993/true").unwrap();
    app.press("切换前后篇").unwrap();
    app.press("系列上一篇 · 朝").unwrap();
    app.wait_for("37/8/false").unwrap();
}

#[test]
fn reader_exports_the_selected_book_in_each_format() {
    let _runtime = common::exclusive_runtime();
    use pixeval_novel::{build_epub_from_text, NovelEpubMetadataDto};
    use serde_json::json;
    let mut png = Cursor::new(Vec::new());
    image::RgbImage::from_pixel(8, 8, image::Rgb([42, 100, 145]))
        .write_to(&mut png, image::ImageFormat::Png).unwrap();
    let original = build_epub_from_text(
        NovelEpubMetadataDto { title: "夏/星".into(), ..Default::default() },
        "[chapter:夜空][[rb:星 > ほし]][uploadimage:42][jump:2][newpage][chapter:薄明][b:朝]".into(),
        [("42.png".into(), png.into_inner())].into_iter().collect(),
    ).unwrap();
    let profile = tempfile::tempdir().unwrap();
    let mut app = start(profile.path());
    app.call_fake("nsh-extra/share", "answer", &[json!({"action":"dismissed"})]).unwrap();
    select_novel(&mut app, ImageData::new(original.clone()));
    app.wait_for("第 1 页正文").unwrap();
    app.press("打开小说目录").unwrap();
    app.press("导出小说").unwrap();
    for (index, (label, ext)) in [("EPUB", "epub"), ("HTML", "html"), ("Markdown", "md"), ("TXT", "txt")].into_iter().enumerate() {
        app.press(label).unwrap();
        app.press("分享小说").unwrap();
        let start = std::time::Instant::now();
        let shared = loop {
            let files = app.call_fake("nsh-extra/share", "shares", &[]).unwrap();
            if let Some(path) = files[index]["files"][0].as_str() { break std::path::PathBuf::from(path); }
            assert!(start.elapsed().as_secs() < 12, "{label}: {:?}", app.screen().texts());
            app.idle(std::time::Duration::from_millis(30)).unwrap();
        };
        assert_eq!(shared.file_name().unwrap().to_str().unwrap(), format!("Pixeval-夏_星.{ext}"));
        if ext == "epub" {
            assert_eq!(std::fs::read(&shared).unwrap(), original);
            continue;
        }
        let body = std::fs::read_to_string(&shared).unwrap();
        assert!(body.contains("夜空") && body.contains("薄明") && body.contains("ほし"));
        assert!(!body.contains("data-document") && !body.contains("<script"));
        match ext {
            "html" | "md" => {
                assert!(body.contains("data:image/png;base64,") && body.contains("href=\"#chapter-2\""));
                if ext == "md" { assert!(body.contains("**朝**")); }
            }
            _ => assert!(body.contains("星（ほし）") && !body.contains("<")),
        }
    }
    app.press("返回目录").unwrap();
    app.press("第 2 页 · 薄明").unwrap();
    app.wait_for("第 2 页正文").unwrap();
}

#[test]
fn android_directory_replaces_only_the_previous_chapters_view() {
    use pixeval_novel::{build_epub_from_text, NovelEpubMetadataDto};

    let _runtime = common::exclusive_runtime();
    let profile = tempfile::tempdir().unwrap();
    let mut app = common::start_entry_on(profile.path(), "../App.tsx", Some(nsh_core::platform::Os::Android));
    let epub = build_epub_from_text(
        NovelEpubMetadataDto::default(),
        "[chapter:朝]朝の本文[newpage][chapter:夜]夜の本文".into(),
        Default::default(),
    ).unwrap();
    select_novel(&mut app, ImageData::new(epub));
    app.wait_for("第 1 页正文").unwrap();
    let first = app.screen().id("id:novel-page").unwrap();
    app.press("打开小说目录").unwrap();
    app.press("第 1 页 · 朝").unwrap();
    app.wait_for_gone("第 2 页 · 夜", std::time::Duration::from_secs(3)).unwrap();
    assert_eq!(app.screen().id("id:novel-page").unwrap(), first);

    app.press("打开小说目录").unwrap();
    app.press("第 2 页 · 夜").unwrap();
    app.wait_for_gone("第 1 页 · 朝", std::time::Duration::from_secs(3)).unwrap();
    app.wait_for("第 2 页正文").unwrap();
    let second = app.screen().id("id:novel-page").unwrap();
    assert_ne!(second, first);
    // A late navigation message from the retired WebView cannot move the current reader.
    app.engine().control().dispatch_event(first, EventKind::Message, EventPayload::Map(vec![(
        "data", PayloadValue::Str(r#"{"document":1,"jump":0}"#.into()),
    )]));
    app.idle(std::time::Duration::from_millis(30)).unwrap();
    assert!(app.screen().matches("第 2 页正文").unwrap());
    app.press("上一页").unwrap();
    app.wait_for("第 1 页正文").unwrap();
    assert_eq!(app.screen().id("id:novel-page").unwrap(), second);
}

#[test]
fn open_exported_novel_follow_spine_and_cache_local_illustration() {
    let _runtime = common::exclusive_runtime();
    use pixeval_novel::{NovelEpubMetadataDto, build_epub_from_text};
    let mut png = Cursor::new(Vec::new());
    image::RgbImage::from_pixel(80, 48, image::Rgb([35, 141, 73]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let png = png.into_inner();
    let epub = build_epub_from_text(
        NovelEpubMetadataDto { title: "離線短篇".into(), ..Default::default() },
        "[chapter:第一章][[rb:星空 > ほしぞら]][[emphasismark:遠方 > ・]][b:太字][i:斜体][uploadimage:42][jump:2][newpage][chapter:第二章]夜明け。".into(),
        [("42.png".into(), png.clone())].into_iter().collect(),
    ).unwrap();
    let digest = hex::encode(Sha256::digest(&epub));
    let profile = tempfile::tempdir().unwrap();
    let mut app = start(profile.path());
    common::open_downloads(&mut app);
    app.on_pick(|_| vec![]);
    app.press("选择小说文件").unwrap();
    app.wait_for("选择小说文件").unwrap();
    app.on_pick(|_| {
        vec![PickedFile::new(
            "broken.epub",
            "application/epub+zip",
            ImageData::new(vec![0]),
        )]
    });
    app.press("选择小说文件").unwrap();
    app.wait_for("无法读取 EPUB 文件").unwrap();
    let data = ImageData::new(epub);
    select_novel(&mut app, data.clone());
    app.wait_for("第 1 页正文").unwrap();
    let web_view = app.screen().id("id:novel-page").unwrap();
    app.press("打开小说目录").unwrap();
    app.wait_for("第 2 页 · 第二章").unwrap();
    app.press("关闭").unwrap();
    app.wait_for("第 1 页正文").unwrap();
    app.press("打开小说目录").unwrap();
    app.press("第 2 页 · 第二章").unwrap();
    app.wait_for("第 2 页正文").unwrap();
    assert_eq!(app.screen().id("id:novel-page").unwrap(), web_view);
    app.wait_for("目录 · 2 / 2").unwrap();
    let control = app.engine().control();
    let jump = |document, page| {
        control.dispatch_event(
            web_view,
            EventKind::Message,
            EventPayload::Map(vec![(
                "data",
                PayloadValue::Str(
                    serde_json::json!({"document": document, "jump": page}).to_string(),
                ),
            )]),
        );
    };
    // The native view now handles messages from successive HTML documents.
    jump(1, 0);
    app.idle(std::time::Duration::from_millis(60)).unwrap();
    assert!(app.screen().matches("第 2 页正文").unwrap());
    jump(2, 0);
    app.wait_for("第 1 页正文").unwrap();
    jump(3, 1);
    app.wait_for("第 2 页正文").unwrap();
    app.set_environment("use headless popup menu", |env| {
        env.os = nsh_core::platform::Os::Windows
    })
    .unwrap();
    app.press("打开小说排版").unwrap();
    app.wait_for("主题 · 跟随系统").unwrap();
    app.press("id:reader-theme-black").unwrap();
    enlarge_font(&mut app);
    app.press("取消").unwrap();
    app.wait_for_gone("主题 · 纯黑", std::time::Duration::from_secs(3))
        .unwrap();
    app.press("打开小说排版").unwrap();
    app.wait_for("主题 · 跟随系统").unwrap();
    app.press("id:reader-theme-sepia").unwrap();
    enlarge_font(&mut app);
    app.press("应用").unwrap();
    app.wait_for_gone("主题 · 护眼", std::time::Duration::from_secs(3))
        .unwrap();
    app.wait_for("第 2 页正文").unwrap();
    assert_eq!(app.screen().id("id:novel-page").unwrap(), web_view);
    // Changing the theme keeps the loaded document and its JS bridge alive.
    jump(4, 0);
    app.wait_for("第 1 页正文").unwrap();
    app.press("下一页").unwrap();
    app.wait_for("第 2 页正文").unwrap();
    app.back().unwrap();
    app.wait_for("选择小说文件").unwrap();
    drop(app);
    let mut reopened = start(profile.path());
    let other = build_epub_from_text(
        NovelEpubMetadataDto::default(),
        "另一部作品[newpage]同名文件".into(),
        Default::default(),
    )
    .unwrap();
    select_novel(&mut reopened, ImageData::new(other));
    reopened.wait_for("第 1 页正文").unwrap();
    reopened.back().unwrap();
    select_novel(&mut reopened, data);
    reopened.wait_for("第 2 页正文").unwrap();
    reopened.wait_for("目录 · 2 / 2").unwrap();
    reopened.press("打开小说排版").unwrap();
    reopened.wait_for("主题 · 护眼").unwrap();
    reopened.wait_for("20").unwrap();
    reopened.press("取消").unwrap();
    reopened
        .wait_for_gone("主题 · 护眼", std::time::Duration::from_secs(3))
        .unwrap();
    reopened.press("上一页").unwrap();
    reopened.wait_for("第 1 页正文").unwrap();
    reopened.back().unwrap();
    drop(reopened);
    let path = |child| profile.path().join(child).display().to_string();
    let runtime = MobileRuntime::open(MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    })
    .unwrap();
    assert_eq!(
        runtime
            .cache()
            .get(format!("epub:{digest}:OEBPS/images/42.png")),
        Some(png)
    );
}
