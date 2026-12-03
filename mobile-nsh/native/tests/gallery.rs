mod common;

use nsh_core::{ImageData, geometry::Size, picker::PickedFile, prelude::px};
use nsh_testing::Headless;
use std::collections::HashSet;
use std::io::{Cursor, Write};
use zip::write::SimpleFileOptions;

fn mixed_comic() -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let images = [20, 80, 40, 160, 26].map(|height| {
        let mut bytes = Cursor::new(Vec::new());
        image::RgbImage::from_pixel(40, height, image::Rgb([height as u8, 20, 70]))
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        bytes.into_inner()
    });
    for index in 0..1000 {
        zip.start_file(format!("{index:04}.png"), SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&images[index % images.len()]).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn mounted_pages(app: &Headless) -> Vec<u32> {
    let pages: Vec<_> = app
        .screen()
        .texts()
        .iter()
        .filter_map(|text| {
            text.strip_prefix("第 ")?
                .strip_suffix(" 页")?
                .parse::<u32>()
                .ok()
        })
        .collect();
    assert_eq!(pages.len(), pages.iter().collect::<HashSet<_>>().len());
    assert!(!pages.is_empty() && pages.len() < 80, "{pages:?}");
    pages
}

#[test]
fn playback_advances_one_page_and_stays_stopped_after_background() {
    use nsh_core::platform::Lifecycle;
    use std::time::Duration;
    let profile = tempfile::tempdir().unwrap();
    let mut app = common::start(profile.path());
    let data = ImageData::new(mixed_comic());
    app.on_pick(move |_| vec![PickedFile::new("播放.cbz", "application/zip", data.clone())]);
    common::open_downloads(&mut app);
    app.press("选择漫画文件").unwrap();
    app.wait_for("阅读第 1 页").unwrap();
    app.press("阅读第 1 页").unwrap();
    app.press("id:reader-more").unwrap();
    app.wait_for("播放范围 · 当前作品的全部页面").unwrap();
    app.press("开始自动播放").unwrap();
    app.wait_for_within("id:page-1",Duration::from_secs(12)).unwrap();
    app.set_environment("background reader",|env|env.lifecycle=Lifecycle::Background).unwrap();
    app.set_environment("foreground reader",|env|env.lifecycle=Lifecycle::Active).unwrap();
    app.press("id:reader-more").unwrap();
    app.wait_for("id:playback-start").unwrap();
    assert!(!app.shows("id:playback-stop"));
    app.back().unwrap();
    app.wait(Duration::from_millis(5200)).unwrap();
    app.wait_for("id:page-1").unwrap();
    app.back().unwrap();
    app.wait_for("阅读第 1 页").unwrap();
}

#[test]
fn mixed_gallery_recycles_cards_and_preserves_the_visible_page() {
    let profile = tempfile::tempdir().unwrap();
    let mut app = common::start(profile.path());
    let portrait = Size::new(px(390.0), px(844.0));
    app.set_viewport(portrait).unwrap();
    let data = ImageData::new(mixed_comic());
    app.on_pick(move |_| vec![PickedFile::new("千页.cbz", "application/zip", data.clone())]);
    common::open_downloads(&mut app);
    app.press("选择漫画文件").unwrap();
    app.wait_for("切换到瀑布流").unwrap();
    app.press("切换到瀑布流").unwrap();
    app.wait_for("id:waterfall").unwrap();
    app.wait_for("id:thumbnail-2").unwrap();
    let bounds = |app: &Headless, label: &str| app.screen().layout(label).unwrap().unwrap().bounds;
    let first = bounds(&app, "阅读第 1 页");
    let tall = bounds(&app, "阅读第 2 页");
    let third = bounds(&app, "阅读第 3 页");
    assert!(tall.size.height > first.size.height);
    assert_eq!(first.origin.x, third.origin.x);
    assert_eq!(third.origin.y, first.origin.y + first.size.height);
    app.scroll("id:waterfall", px(12_000.0)).unwrap();
    let pages = mounted_pages(&app);
    assert!(pages.iter().all(|&p| p > 60), "{pages:?}");
    let page = pages
        .iter()
        .copied()
        .find(|p| {
            !app.screen()
                .layout(&format!("阅读第 {p} 页"))
                .unwrap()
                .unwrap()
                .clipped
        })
        .unwrap();
    app.press(&format!("阅读第 {page} 页")).unwrap();
    app.wait_for(&format!("id:page-{}", page - 1)).unwrap();
    app.back().unwrap();
    app.wait_for(&format!("阅读第 {page} 页")).unwrap();
    assert_eq!(mounted_pages(&app), pages);
    let top = bounds(&app, "id:waterfall").origin.y.0;
    let (anchor, y, height) = pages
        .iter()
        .filter_map(|&p| {
            let rect = bounds(&app, &format!("阅读第 {p} 页"));
            let y = rect.origin.y.0;
            let height = rect.size.height.0;
            (y <= top && top < y + height).then_some((p, y, height))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
        .unwrap();
    let fraction = (top - y) / height;
    app.set_viewport(Size::new(px(844.0), px(390.0))).unwrap();
    let wide = mounted_pages(&app);
    let restored = bounds(&app, &format!("阅读第 {anchor} 页"));
    let restored_y = restored.origin.y.0 + restored.size.height.0 * fraction;
    assert!((restored_y - bounds(&app, "id:waterfall").origin.y.0).abs() < 2.0);
    // Projecting a different column across the screen top must not replace the saved card.
    app.set_viewport(portrait).unwrap();
    let returned = bounds(&app, &format!("阅读第 {anchor} 页"));
    assert!(
        (returned.origin.y.0 - y).abs() < 2.0,
        "page {anchor} moved from {y} to {} after rotating back", returned.origin.y.0
    );
    app.set_viewport(Size::new(px(844.0), px(390.0))).unwrap();
    app.press("切换到网格").unwrap();
    app.wait_for("切换到瀑布流").unwrap();
    let grid = mounted_pages(&app);
    assert!(
        grid.iter().any(|p| wide.contains(p)),
        "{wide:?} -> {grid:?}"
    );
}
