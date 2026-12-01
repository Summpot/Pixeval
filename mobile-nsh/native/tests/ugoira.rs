mod common;

use nsh_core::{ImageData, picker::PickedFile};
use nsh_testing::Headless;
use std::io::{Cursor, Write};
use std::time::Duration;
use zip::write::SimpleFileOptions;

fn png(rgb: [u8; 3]) -> Vec<u8> {
    let mut data = Cursor::new(Vec::new());
    image::RgbImage::from_pixel(12, 16, image::Rgb(rgb))
        .write_to(&mut data, image::ImageFormat::Png)
        .unwrap();
    data.into_inner()
}

fn frame_zip() -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in [
        ("b.png", png([0, 200, 30])),
        ("readme.txt", b"extra entry".to_vec()),
        ("broken.png", vec![0]),
        ("a.png", png([0, 0, 255])),
        ("z.png", png([240, 0, 0])),
    ] {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(&bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn pick(app: &mut Headless, metadata: &str, archive: Option<Vec<u8>>) {
    let mut files = vec![PickedFile::new(
        "metadata.json",
        "application/json",
        ImageData::new(metadata.as_bytes().to_vec()),
    )];
    if let Some(bytes) = archive {
        files.push(PickedFile::new(
            "舞.zip",
            "application/zip",
            ImageData::new(bytes),
        ));
    }
    let mut files = files.into_iter();
    app.on_pick(move |_| files.next().into_iter().collect());
    app.press("选择 Ugoira 动图").unwrap();
}

fn assert_thumb_bounds(app: &Headless) {
    use nsh_core::prelude::px;
    let track = app
        .screen()
        .layout("id:ugoira-seek")
        .unwrap()
        .unwrap()
        .bounds;
    let thumb = app
        .screen()
        .layout("id:ugoira-seek >> role:adjustable")
        .unwrap()
        .unwrap()
        .bounds;
    assert_eq!((thumb.size.width, thumb.size.height), (px(44.), px(44.)));
    // Headless reports Yoga bounds before the native Slider's -50%, -50%
    // thumb transform. Android's SeekBar rectangle includes that transform.
    let left = thumb.origin.x - thumb.size.width * 0.5;
    let top = thumb.origin.y - thumb.size.height * 0.5;
    assert!(
        left >= track.origin.x + px(8.)
            && left + thumb.size.width <= track.origin.x + track.size.width - px(8.)
            && top == track.origin.y,
        "thumb {thumb:?}, track {track:?}"
    );
}

#[test]
fn play_pause_replay_and_recover_from_bad_files() {
    let _runtime = common::exclusive_runtime();
    let profile = tempfile::tempdir().unwrap();
    let mut app = common::start(profile.path());
    common::open_downloads(&mut app);
    pick(&mut app, "{}", None);
    app.wait_for("无法读取动图帧元数据").unwrap();
    let missing = r#"{"frames":[{"file":"lost.png","delay":50}]}"#;
    pick(&mut app, missing, Some(frame_zip()));
    app.wait_for("动图缺少帧：lost.png").unwrap();
    let valid = r#"{"ugoira_metadata":{"frames":[{"file":"z.png","delay":180},{"file":"b.png","delay":240},{"file":"a.png","delay":400}]}}"#;
    pick(&mut app, valid, None);
    app.wait_for_gone("正在打开…", Duration::from_secs(3))
        .unwrap();
    pick(&mut app, valid, Some(frame_zip()));
    app.wait_for("第 2 / 3 帧 · 共 820 毫秒").unwrap();
    app.press("暂停").unwrap();
    app.wait_for("播放").unwrap();
    let paused = app.screen().texts().join(" ");
    app.wait(Duration::from_millis(920)).unwrap();
    assert_eq!(app.screen().texts().join(" "), paused);
    let thumb = app
        .screen()
        .id("id:ugoira-seek >> role:adjustable")
        .unwrap();
    let position = |frame| format!("第 {frame} / 3 帧 · 共 820 毫秒");
    let current = (1..=3).find(|&frame| app.shows(&position(frame))).unwrap();
    assert_thumb_bounds(&app);
    let to_start = (1..current).rev().map(|frame| ("decrement", frame));
    for (action, frame) in to_start.chain([("increment", 2), ("increment", 3)]) {
        use nsh_core::{EventKind, EventPayload, PayloadValue};
        app.engine().control().dispatch_event(
            thumb,
            EventKind::AccessibilityAction,
            EventPayload::Map(vec![("actionName", PayloadValue::Str(action.into()))]),
        );
        app.wait_for(&position(frame)).unwrap();
        assert_thumb_bounds(&app);
    }
    app.press("播放").unwrap();
    app.wait_for("第 3 / 3 帧 · 共 820 毫秒").unwrap();
    use nsh_core::platform::Lifecycle;
    for state in [Lifecycle::Inactive, Lifecycle::Background] {
        app.set_environment("leave foreground", |env| env.lifecycle = state)
            .unwrap();
        app.wait_for("播放").unwrap();
        let before = app.screen().texts().join(" ");
        app.wait(Duration::from_millis(980)).unwrap();
        app.set_environment("return to player", |env| env.lifecycle = Lifecycle::Active)
            .unwrap();
        assert_eq!(before, app.screen().texts().join(" "));
        app.press("播放").unwrap();
        app.wait_for("暂停").unwrap();
    }
    app.wait_for("第 1 / 3 帧 · 共 820 毫秒").unwrap();
    app.press("从头播放").unwrap();
    app.wait_for("第 1 / 3 帧 · 共 820 毫秒").unwrap();
    app.back().unwrap();
    app.wait_for("选择 Ugoira 动图").unwrap();
    pick(
        &mut app,
        r#"{"frames":[{"file":"broken.png","delay":20}]}"#,
        Some(frame_zip()),
    );
    app.wait_until("显示损坏的帧号", Duration::from_secs(3), |screen| {
        screen
            .texts()
            .iter()
            .any(|text| text.starts_with("第 1 帧："))
    })
    .unwrap();
    app.back().unwrap();
    app.wait_for("选择 Ugoira 动图").unwrap();

    let truncated =
        r#"{"frames":[{"file":"z.png","delay":800},{"file":"broken.png","delay":100}]}"#;
    pick(&mut app, truncated, Some(frame_zip()));
    let wait_for_failure = |app: &mut Headless| {
        app.wait_until("invalid second frame", Duration::from_secs(4), |screen| {
            screen
                .texts()
                .iter()
                .any(|text| text.starts_with("第 2 帧："))
        })
        .unwrap();
    };
    wait_for_failure(&mut app);
    app.press("从头播放").unwrap();
    app.wait_for("暂停").unwrap();
    app.wait_for("第 1 / 2 帧 · 共 900 毫秒").unwrap();
    wait_for_failure(&mut app);
    app.press("id:ugoira-close").unwrap();
    app.wait_for("选择 Ugoira 动图").unwrap();
}

#[test]
fn single_frame_remains_visible_with_overlaid_controls_at_double_text_size() {
    use nsh_core::{geometry::Size, platform::Os, prelude::px};
    let _runtime = common::exclusive_runtime();
    let profile = tempfile::tempdir().unwrap();
    let mut app = common::start_entry_on(profile.path(), "../App.tsx", Some(Os::Android));
    common::open_downloads(&mut app);
    app.set_viewport(Size::new(px(320.), px(560.))).unwrap();
    pick(
        &mut app,
        r#"{"frames":[{"file":"z.png","delay":500}]}"#,
        Some(frame_zip()),
    );
    let position = "第 1 / 1 帧 · 共 500 毫秒";
    app.wait_for(position).unwrap();
    let bounds = |app: &Headless, id: &str| {
        let layout = app.screen().layout(id).unwrap().unwrap();
        assert!(
            !layout.hidden && !layout.clipped,
            "{id} must be fully visible"
        );
        layout.bounds
    };
    let canvas = bounds(&app, "id:ugoira-canvas");
    app.set_environment("double text size", |env| env.font_scale = 2.)
        .unwrap();
    let panel = bounds(&app, "id:ugoira-controls");
    let caption = bounds(&app, "id:ugoira-position");
    let close = bounds(&app, "id:ugoira-close");
    let play = bounds(&app, "id:ugoira-play-pause");
    let seek = bounds(&app, "id:ugoira-seek");
    assert_thumb_bounds(&app);
    let replay = bounds(&app, "id:ugoira-replay");
    assert_eq!(canvas, bounds(&app, "id:ugoira-canvas"));
    assert!(
        close.origin.y >= canvas.origin.y && close.origin.y + close.size.height <= panel.origin.y
    );
    assert_eq!(
        panel.origin.y + panel.size.height,
        canvas.origin.y + canvas.size.height
    );
    assert!(
        caption.origin.y >= panel.origin.y
            && caption.origin.y + caption.size.height <= seek.origin.y
    );
    assert!(
        play.origin.x + play.size.width <= seek.origin.x
            && seek.origin.x + seek.size.width <= replay.origin.x
    );
    for target in [close, play, seek, replay] {
        assert!(target.size.width >= px(44.) && target.size.height >= px(44.));
        assert!(
            target.origin.x >= canvas.origin.x
                && target.origin.x + target.size.width <= canvas.origin.x + canvas.size.width
        );
    }
    assert!(!app.screen().enabled("id:ugoira-play-pause").unwrap());
    assert!(!app.screen().enabled("id:ugoira-seek").unwrap());
    app.press("id:ugoira-replay").unwrap();
    app.wait_for(position).unwrap();
    app.press("id:ugoira-close").unwrap();
    app.wait_for("选择 Ugoira 动图").unwrap();
}
