mod common;
use common::start;
use nsh_core::{ImageData, picker::PickedFile};
use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use sha2::{Digest, Sha256};
use std::io::Cursor;

#[test]
fn open_exported_novel_follow_spine_and_cache_local_illustration() {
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
    app.wait_for("选择小说文件").unwrap();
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
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "export.epub",
            "application/epub+zip",
            data.clone(),
        )]
    });
    app.press("选择小说文件").unwrap();
    app.wait_for("id:novel-page-0").unwrap();
    app.press("下一页").unwrap();
    app.wait_for("id:novel-page-1").unwrap();
    app.wait_for("2 / 2").unwrap();
    app.press("上一页").unwrap();
    app.wait_for("id:novel-page-0").unwrap();
    app.back().unwrap();
    app.wait_for("选择小说文件").unwrap();
    drop(app);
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
