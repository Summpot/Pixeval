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

#[test]
fn play_pause_replay_and_recover_from_bad_files() {
    let profile = tempfile::tempdir().unwrap();
    let mut app = common::start(profile.path());
    app.wait_for("选择 Ugoira 动图").unwrap();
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
}
