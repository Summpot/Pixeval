mod common;
use nsh_core::{ImageData, picker::PickedFile};
use std::time::Duration;

#[test]
fn picking_and_cancelling_never_submits_a_picture_or_retains_a_closed_selection() {
    let profile = tempfile::tempdir().unwrap();
    let mut app = common::start(profile.path());
    let mut pixels = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(8, 4)
        .write_to(&mut pixels, image::ImageFormat::Png)
        .unwrap();
    let bytes = ImageData::new(pixels.into_inner());
    app.on_pick(move |_| vec![PickedFile::new("fixture.png", "image/png", bytes.clone())]);
    app.wait_for_within("以图搜图", Duration::from_secs(30))
        .unwrap();
    app.press("以图搜图").unwrap();
    app.press("发送图片并检索").unwrap();
    app.wait_for("请填写 SauceNAO API 密钥").unwrap();
    app.press("选择图片").unwrap();
    app.wait_for("fixture.png").unwrap();
    app.on_pick(|_| vec![]);
    app.press("选择图片").unwrap();
    app.wait_for("已取消选择").unwrap();
    app.wait_for("fixture.png").unwrap();
    app.back().unwrap();
    app.press("以图搜图").unwrap();
    app.type_text("id:sauce-key", "fixture").unwrap();
    app.press("发送图片并检索").unwrap();
    app.wait_for("请先选择图片").unwrap();
}
