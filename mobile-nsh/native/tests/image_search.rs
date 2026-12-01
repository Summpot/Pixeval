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
    app.wait_for("id:image-selection-preview").unwrap();
    app.on_pick(|_| vec![PickedFile::new("broken.png", "image/png", ImageData::new(b"bad".to_vec()))]);
    app.press("选择图片").unwrap();
    app.wait_for("请选择 JPEG、PNG 或 WebP 图片").unwrap();
    app.wait_for("fixture.png").unwrap();
    app.wait_for("id:image-selection-preview").unwrap();
    app.on_pick(|_| vec![]);
    app.press("选择图片").unwrap();
    app.wait_for("已取消选择").unwrap();
    app.wait_for("fixture.png").unwrap();
    app.press("id:image-selection-clear").unwrap();
    app.wait_for_gone("id:image-selection-preview", Duration::from_secs(3)).unwrap();
    let mut second = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(5, 3).write_to(&mut second, image::ImageFormat::Png).unwrap();
    let image = ImageData::new(second.into_inner());
    app.on_pick(move |_| vec![PickedFile::new("second.png", "image/png", image.clone())]);
    app.press("选择图片").unwrap();
    app.wait_for("second.png").unwrap();
    app.back().unwrap();
    app.press("以图搜图").unwrap();
    app.wait_for_gone("id:image-selection-preview", Duration::from_secs(3)).unwrap();
    app.press("id:image-key-toggle").unwrap();
    app.type_text("id:sauce-key", "fixture").unwrap();
    app.press("发送图片并检索").unwrap();
    app.wait_for("请先选择图片").unwrap();
}
