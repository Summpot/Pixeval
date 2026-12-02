mod common;
#[path = "common/presented_modal.rs"]
mod presented_modal;
use common::start;
use nsh_core::{ImageData, geometry::Size, picker::PickedFile, prelude::px};
use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use presented_modal::PresentedModal;
use sha2::{Digest, Sha256};
use std::io::{Cursor, Write};
use std::time::Duration;
use zip::write::SimpleFileOptions;

fn comic() -> Vec<u8> {
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in (0..20).rev() {
        let name = format!("{index:04}.png");
        let color = match index {
            0 => [200, 0, 0],
            1 => [0, 0, 255],
            _ => [index, 30, 180],
        };
        let height = match index {
            10 => 2400,
            19 => 12,
            _ => 80,
        };
        let pixels = image::RgbImage::from_pixel(40, height, image::Rgb(color));
        let mut png = Cursor::new(Vec::new());
        pixels.write_to(&mut png, image::ImageFormat::Png).unwrap();
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(&png.into_inner()).unwrap();
    }
    archive.finish().unwrap().into_inner()
}

#[test]
fn adjacent_art_retries_without_losing_the_page_and_updates_the_gallery() {
    let profile = tempfile::tempdir().unwrap();
    let mut app = common::start_entry(profile.path(), "../tests/fixtures/AdjacentArtwork.tsx");
    app.wait_for("3 / 3").unwrap();
    app.press("id:reader-more").unwrap();
    app.press("下一作品 · 海").unwrap();
    app.wait_for("Error: 请求暂时失败").unwrap();
    app.back().unwrap();
    app.wait_for("3 / 3").unwrap();
    app.press("id:reader-more").unwrap();
    app.press("下一作品 · 海").unwrap();
    app.wait_for("1 / 2").unwrap();
    app.press("id:reader-more").unwrap();
    app.wait_for("上一作品 · 山").unwrap();
    app.wait_for("缩略图 · 9007199254740993 · 2").unwrap();
}

#[test]
fn open_comic_read_pages_and_return_to_the_grid() {
    let profile = tempfile::tempdir().unwrap();
    let mut app = start(profile.path());
    app.call_fake(
        "nsh-extra/share",
        "answer",
        &[serde_json::json!({"action": "dismissed"})],
    )
    .unwrap();
    common::open_downloads(&mut app);
    app.on_pick(|_| vec![]);
    app.press("选择漫画文件").unwrap();
    app.wait_for("选择漫画文件").unwrap();
    app.on_pick(|_| {
        vec![PickedFile::new(
            "damaged.cbz",
            "application/zip",
            ImageData::new(vec![0]),
        )]
    });
    app.press("选择漫画文件").unwrap();
    app.wait_for("无法读取 ZIP / CBZ 文件").unwrap();
    let archive = comic();
    let digest = hex::encode(Sha256::digest(&archive));
    let bytes = ImageData::new(archive);
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "短篇漫画.cbz",
            "application/zip",
            bytes.clone(),
        )]
    });
    app.press("选择漫画文件").unwrap();
    app.wait_for("第 2 页").unwrap();
    app.wait_for("id:thumbnail-1").unwrap();
    app.press("第 2 页").unwrap();
    app.wait_for("2 / 20").unwrap();
    app.wait_for("id:page-1").unwrap();
    let canvas = |app: &nsh_testing::Headless| app.screen().layout("id:reader-canvas").unwrap().unwrap().bounds;
    let original_canvas = canvas(&app);
    app.press("阅读画面").unwrap();
    app.wait(std::time::Duration::from_millis(400)).unwrap();
    assert!(!app.shows("id:reader-toolbar-bottom"));
    assert_eq!(canvas(&app), original_canvas);
    app.press("阅读画面").unwrap();
    app.wait_for("id:reader-toolbar-top").unwrap();
    assert_eq!(canvas(&app), original_canvas);
    app.press("id:reader-share").unwrap();
    app.wait_for("分享本页").unwrap();
    app.press("分享本页").unwrap();
    app.wait_for("分享本页").unwrap();
    app.back().unwrap();
    app.press("2 / 20").unwrap();
    app.wait_for("id:pick-page-2").unwrap();
    app.press("id:pick-page-2").unwrap();
    app.wait_for("转到第 3 页").unwrap();
    let picker = PresentedModal::capture(&app, "转到第 3 页");
    app.back().unwrap();
    picker.wait_for_dismissal(&mut app, Duration::from_secs(5));
    app.wait_for("id:page-1").unwrap();
    app.press("2 / 20").unwrap();
    app.wait_for("转到第 2 页").unwrap();
    app.press("id:pick-page-2").unwrap();
    app.press("转到第 3 页").unwrap();
    app.wait_for("id:page-2").unwrap();
    app.press("上一页").unwrap();
    app.wait_for("2 / 20").unwrap();
    app.press("上一页").unwrap();
    app.wait_for("1 / 20").unwrap();
    app.wait_for("id:page-0").unwrap();
    app.back().unwrap();
    app.wait_for("第 2 页").unwrap();
    app.scroll("第 2 页", px(712.0)).unwrap();
    app.wait_for("第 11 页").unwrap();
    app.press("第 11 页").unwrap();
    app.wait_for("id:page-10").unwrap();
    app.press("id:reader-mode").unwrap();
    app.press("适宽").unwrap();
    app.wait_for("id:long-page-10").unwrap();
    app.scroll("id:long-reader", px(400.0)).unwrap();
    let fraction = |app: &nsh_testing::Headless, viewport: &str| {
        let rect = |id| app.screen().layout(id).unwrap().unwrap().bounds;
        let page = rect("id:long-page-10");
        (rect(viewport).origin.y.0 - page.origin.y.0) / page.size.height.0
    };
    let original = fraction(&app, "id:long-reader");
    app.press("11 / 20").unwrap();
    app.press("转到第 11 页").unwrap();
    assert_eq!(fraction(&app, "id:long-reader"), original);
    app.press("id:reader-mode").unwrap();
    app.press("连续阅读").unwrap();
    app.wait_for("id:continuous-reader").unwrap();
    app.wait_for("id:long-page-10").unwrap();
    assert!((fraction(&app, "id:continuous-reader") - original).abs() < 0.001);
    app.scroll("id:continuous-reader", px(800.0)).unwrap();
    let inside = fraction(&app, "id:continuous-reader");
    assert!(inside > original + 0.02);
    app.set_viewport(Size::new(px(844.0), px(390.0))).unwrap();
    app.wait_for("id:long-page-10").unwrap();
    assert!((fraction(&app, "id:continuous-reader") - inside).abs() < 0.001);
    app.press("id:reader-mode").unwrap();
    app.press("逐页阅读").unwrap();
    app.wait_for("id:long-page-10").unwrap();
    assert!((fraction(&app, "id:long-reader") - inside).abs() < 0.001);
    app.press("id:reader-mode").unwrap();
    app.press("连续阅读").unwrap();
    app.wait_for("id:continuous-reader").unwrap();
    app.press("11 / 20").unwrap();
    app.wait_for("id:pick-page-18").unwrap();
    app.press("id:pick-page-18").unwrap();
    app.press("转到第 19 页").unwrap();
    app.wait_for("19 / 20").unwrap();
    app.scroll("id:continuous-reader", px(1_700.0)).unwrap();
    app.wait_for("20 / 20").unwrap();
    app.wait_for("id:long-page-19").unwrap();
    app.press("id:reader-share").unwrap();
    app.press("分享本页").unwrap();
    app.wait_for_within("分享本页", std::time::Duration::from_secs(30)).unwrap();
    app.back().unwrap();
    app.press("上一页").unwrap();
    app.wait_for("19 / 20").unwrap();
    app.press("下一页").unwrap();
    app.wait_for("20 / 20").unwrap();
    app.press("id:reader-mode").unwrap();
    app.wait_for("逐页阅读").unwrap();
    let mode_sheet = PresentedModal::capture(&app, "逐页阅读");
    app.press("逐页阅读").unwrap();
    app.wait_for("id:long-page-19").unwrap();
    mode_sheet.wait_for_dismissal(&mut app, Duration::from_secs(5));
    app.back().unwrap();
    app.set_viewport(Size::new(px(390.0), px(844.0))).unwrap();
    app.wait_for("第 11 页").unwrap();
    app.press("第 11 页").unwrap();
    app.press("id:reader-mode").unwrap();
    app.press("适宽").unwrap();
    app.press("下一页").unwrap();
    app.wait_for("id:long-page-11").unwrap();
    app.press("id:reader-mode").unwrap();
    app.wait_for("整页").unwrap();
    let mode_sheet = PresentedModal::capture(&app, "整页");
    app.press("整页").unwrap();
    app.wait_for("id:page-11").unwrap();
    mode_sheet.wait_for_dismissal(&mut app, Duration::from_secs(5));
    app.back().unwrap();
    app.wait_for("第 11 页").unwrap();
    app.back().unwrap();
    app.wait_for("选择漫画文件").unwrap();
    let path = |child| profile.path().join(child).display().to_string();
    let runtime = MobileRuntime::open(MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    })
    .unwrap();
    let shared = app.call_fake("nsh-extra/share", "shares", &[]).unwrap();
    let shared = shared.as_array().unwrap();
    assert_eq!(shared.len(), 2);
    for (sheet, page) in shared.iter().zip([1, 19]) {
        assert_eq!(sheet["title"], format!("短篇漫画.cbz · 第 {} 页", page + 1));
        let file = std::path::Path::new(sheet["files"][0].as_str().unwrap());
        assert_eq!(
            file.file_name().unwrap().to_str().unwrap(),
            format!("第{:04}页.png", page + 1)
        );
        assert_eq!(
            std::fs::read(file).unwrap(),
            runtime
                .cache()
                .get(format!("comic:{digest}:{page}"))
                .unwrap()
        );
    }
    for (page, color) in [[200, 0, 0], [0, 0, 255]].into_iter().enumerate() {
        let bytes = runtime
            .cache()
            .get(format!("comic:{digest}:{page}"))
            .unwrap();
        let pixels = image::load_from_memory(&bytes).unwrap().into_rgb8();
        assert_eq!(pixels.get_pixel(0, 0).0, color);
        let preview = runtime
            .cache()
            .get(format!("comic:{digest}:{page}:thumb:256:png:v1"))
            .unwrap();
        let thumbnail = image::load_from_memory(&preview).unwrap().into_rgb8();
        assert_eq!(thumbnail.get_pixel(0, 0).0, color);
    }
}
