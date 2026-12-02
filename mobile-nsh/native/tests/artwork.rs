mod common;
#[path = "common/presented_modal.rs"]
mod presented_modal;

use image::{ImageFormat, Rgb, RgbImage};
use nsh_core::{geometry::Size, prelude::px};
use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use serde_json::json;
use std::{fs, io::Cursor, path::Path};

fn record(runtime: &MobileRuntime, id: usize, path: &Path, state: u32) {
    let payload = json!({
        "id": id, "title": format!("作品 {id}"), "image_urls": {}, "create_date": "2026-02-14T00:00:00Z",
        "user":{"id":99,"name":"画师","account":"artist"}, "page_count":1,
        "meta_single_page":{"original_image_url":format!("https://i.pximg.net/{id}.png")}
    });
    runtime
        .storage()
        .download()
        .add_or_replace_download_history(
            id.to_string(),
            Some("Mako.Model.Illustration".into()),
            path.display().to_string(),
            state,
            Some("Original".into()),
            None,
            payload.to_string(),
        )
        .unwrap();
}

fn file_name(id: usize) -> String {
    let ext = ["png", "webp", "JPG"][id % 3];
    format!("插画-{id}.{ext}")
}

#[test]
fn read_private_art_and_return_to_the_same_card_after_scrolling() {
    let root = tempfile::tempdir().unwrap();
    let path = |name: &str| root.path().join(name).display().to_string();
    let dirs = MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    };
    let runtime = MobileRuntime::open(dirs.clone()).unwrap();
    let directory = Path::new(&dirs.downloads);
    let images = [
        (720, ImageFormat::Png),
        (32, ImageFormat::WebP),
        (80, ImageFormat::Jpeg),
    ]
    .map(|(height, format)| {
        let mut bytes = Cursor::new(Vec::new());
        RgbImage::from_pixel(48, height, Rgb([height as u8, 12, 70]))
            .write_to(&mut bytes, format)
            .unwrap();
        bytes.into_inner()
    });
    for id in 1..=72 {
        let file = directory.join(file_name(id));
        fs::write(&file, &images[id % 3]).unwrap();
        record(&runtime, id, &file, 7);
    }
    for (id, file, state) in [
        (91, root.path().join("outside.png"), 7),
        (92, directory.join("paused.png"), 3),
    ] {
        fs::write(&file, &images[0]).unwrap();
        record(&runtime, id, &file, state);
    }
    record(&runtime, 93, &directory.join("absent.png"), 7);
    drop(runtime);

    let mut app = common::start(root.path());
    app.set_viewport(Size::new(px(390.0), px(844.0))).unwrap();
    common::open_downloads(&mut app);
    app.press("已下载的插画").unwrap();
    app.wait_for("共 72 件作品").unwrap();
    app.wait_for("id:artwork-flow").unwrap();
    app.scroll("id:artwork-flow", px(3400.0)).unwrap();
    let visible = |app: &nsh_testing::Headless| -> Vec<usize> {
        app.screen()
            .texts()
            .iter()
            .filter_map(|t| t.strip_prefix("作品 ")?.parse().ok())
            .collect()
    };
    let before = visible(&app);
    assert!(before.len() < 40);
    let work = *before
        .iter()
        .find(|&&id| {
            id.is_multiple_of(3)
                && !app
                    .screen()
                    .layout(&format!("阅读《作品 {id}》"))
                    .unwrap()
                    .unwrap()
                    .clipped
        })
        .unwrap_or_else(|| {
            panic!(
                "no visible long work among {before:?}; screen: {:?}",
                app.screen().texts()
            )
        });
    let label = format!("阅读《作品 {work}》");
    let file = file_name(work);
    app.wait_for(&format!("id:preview-{file}")).unwrap();
    let bounds = app.screen().layout(&label).unwrap().unwrap().bounds;
    app.press(&label).unwrap();
    app.wait_for(&format!("id:art-{file}")).unwrap();
    app.press("id:reader-share").unwrap();
    assert!(!app.screen().matches("分享原图").unwrap());
    app.back().unwrap();
    app.call_fake(
        "nsh-extra/share",
        "answer",
        &[json!({"action":"dismissed"})],
    )
    .unwrap();
    app.press("id:reader-mode").unwrap();
    app.press("适宽").unwrap();
    app.wait_for(&format!("id:long-art-{file}")).unwrap();
    app.scroll("id:artwork-long-reader", px(900.0)).unwrap();
    app.press("下一件作品").unwrap();
    app.wait_for(&format!("id:long-art-{}", file_name(work - 1)))
        .unwrap();
    app.press("id:reader-share").unwrap();
    app.wait_for("分享原图").unwrap();
    app.press("分享原图").unwrap();
    app.wait_for("分享原图").unwrap();
    app.back().unwrap();
    let shares = app.call_fake("nsh-extra/share", "shares", &[]).unwrap();
    assert_eq!(shares[0]["title"], format!("作品 {}", work - 1));
    assert_eq!(shares[0]["anchored"], true);
    let shared = Path::new(shares[0]["files"][0].as_str().unwrap());
    assert_eq!(
        shared.canonicalize().unwrap(),
        directory.join(file_name(work - 1)).canonicalize().unwrap()
    );
    assert_eq!(fs::read(shared).unwrap(), images[(work - 1) % 3]);
    app.press("上一件作品").unwrap();
    app.wait_for(&format!("id:long-art-{file}")).unwrap();
    app.press("id:reader-share").unwrap();
    app.wait_for("分享原图").unwrap();
    app.press("分享原图").unwrap();
    app.wait_for("分享原图").unwrap();
    app.back().unwrap();
    let shares = app.call_fake("nsh-extra/share", "shares", &[]).unwrap();
    assert_eq!(shares.as_array().unwrap().len(), 2);
    assert_eq!(shares[1]["title"], format!("作品 {work}"));
    let viewport = app
        .screen()
        .layout("id:artwork-long-reader")
        .unwrap()
        .unwrap()
        .bounds;
    let original = app
        .screen()
        .layout(&format!("id:long-art-{file}"))
        .unwrap()
        .unwrap()
        .bounds;
    assert_eq!(original.origin.y, viewport.origin.y);
    app.back().unwrap();
    app.wait_for(&label).unwrap();
    assert_eq!(visible(&app), before);
    assert_eq!(app.screen().layout(&label).unwrap().unwrap().bounds, bounds);
    let stats = MobileRuntime::open(dirs.clone()).unwrap().cache().stats();
    assert!(stats.entry_count > 0 && stats.entry_count < 72);

    // Removing a newer work changes the column assignments. Refresh must
    // restore the file and the fraction crossing the top, not its old index.
    let top = app
        .screen()
        .layout("id:artwork-flow")
        .unwrap()
        .unwrap()
        .bounds
        .origin
        .y
        .0;
    let (anchor_id, anchor_y, anchor_height) = before
        .iter()
        .filter_map(|id| {
            let bounds = app
                .screen()
                .layout(&format!("阅读《作品 {id}》"))
                .unwrap()
                .unwrap()
                .bounds;
            let y = bounds.origin.y.0;
            let height = bounds.size.height.0;
            (y <= top && top < y + height).then_some((*id, y, height))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
        .unwrap();
    let fraction = (top - anchor_y) / anchor_height;
    fs::remove_file(directory.join(file_name(72))).unwrap();
    app.press("刷新").unwrap();
    app.wait_for("共 71 件作品").unwrap();
    let restored = app
        .screen()
        .layout(&format!("阅读《作品 {anchor_id}》"))
        .unwrap()
        .unwrap()
        .bounds;
    assert!((restored.origin.y.0 + restored.size.height.0 * fraction - top).abs() < 2.0);

    fs::remove_file(directory.join(&file)).unwrap();
    app.press(&label).unwrap();
    app.wait_for("作品文件已移除或移动，请刷新作品流").unwrap();
    app.press("id:reader-share").unwrap();
    app.wait_for("分享原图").unwrap();
    let timeout = std::time::Duration::from_secs(8);
    let share_modal = presented_modal::PresentedModal::capture(&app, "分享原图");
    let previous_dialogs = app.screen().dialogs().len();
    app.answer_dialogs_myself();
    app.press("分享原图").unwrap();
    app.wait_until("missing-file share error", timeout, |screen| {
        screen.dialogs().len() > previous_dialogs
    })
    .unwrap();
    let dialog = app
        .pending_dialog()
        .expect("the share error is awaiting dismissal");
    assert_eq!(dialog.title.as_deref(), Some("无法分享文件"));
    assert_eq!(dialog.message.as_deref(), Some("作品文件已移除或移动"));
    app.answer_dialog(nsh_testing::DialogAnswer::Press("关闭".into()))
        .unwrap();
    let shares = app.call_fake("nsh-extra/share", "shares", &[]).unwrap();
    assert_eq!(shares.as_array().unwrap().len(), 2);
    app.back().unwrap();
    share_modal.wait_for_dismissal(&mut app, timeout);
    app.back().unwrap();
    app.wait_for("id:artwork-flow").unwrap();
    app.press("刷新").unwrap();
    app.wait_for("共 70 件作品").unwrap();
    assert!(!app.screen().matches(&label).unwrap());
    assert!(visible(&app).iter().any(|id| before.contains(id)));

    // Travel beyond the gallery's mounted cards, then use system Back once.
    app.scroll("id:artwork-flow", px(-50000.0)).unwrap();
    app.press("阅读《作品 71》").unwrap();
    app.wait_for("1 / 70").unwrap();
    for _ in 0..16 {
        app.press("下一件作品").unwrap();
    }
    let expected = if work >= 55 { 54 } else { 55 };
    app.wait_for("17 / 70").unwrap();
    app.wait_for(&format!("id:art-{}", file_name(expected)))
        .unwrap();
    app.back().unwrap();
    let last = format!("阅读《作品 {expected}》");
    app.wait_for(&last).unwrap();
    assert!(!app.screen().layout(&last).unwrap().unwrap().clipped);
}
