use nsh_core::{ImageData, picker::PickedFile};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Write};
use std::path::Path;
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
        let height = if index == 10 { 2400 } else { 80 };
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
fn open_comic_read_pages_and_return_to_the_grid() {
    let profile = tempfile::tempdir().unwrap();
    let sets = vec![nsh_base::registry(), pixeval_nsh::registry()];
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("../App.tsx");
    let bundle = nsh_testing::compile_tsx(entry, &sets).unwrap();
    let mut config = EngineConfig::new(bundle);
    config.ui_sets = sets;
    config.data_dir = Some(profile.path().to_owned());
    let mut app = Headless::start(config).unwrap();
    app.wait_for("选择漫画文件").unwrap();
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
    app.press("上一页").unwrap();
    app.wait_for("1 / 20").unwrap();
    app.wait_for("id:page-0").unwrap();
    app.back().unwrap();
    app.wait_for("第 2 页").unwrap();
    app.scroll("第 2 页", nsh_core::prelude::px(712.0)).unwrap();
    app.wait_for("第 11 页").unwrap();
    app.press("第 11 页").unwrap();
    app.wait_for("id:page-10").unwrap();
    app.press("适宽").unwrap();
    app.wait_for("id:long-page-10").unwrap();
    app.scroll("id:long-reader", nsh_core::prelude::px(400.0))
        .unwrap();
    app.press("下一页").unwrap();
    app.wait_for("id:long-page-11").unwrap();
    app.press("整页").unwrap();
    app.wait_for("id:page-11").unwrap();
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
    for (page, color) in [[200, 0, 0], [0, 0, 255]].into_iter().enumerate() {
        let bytes = runtime
            .cache()
            .get(format!("comic:{digest}:{page}"))
            .unwrap();
        let pixels = image::load_from_memory(&bytes).unwrap().into_rgb8();
        assert_eq!(pixels.get_pixel(0, 0).0, color);
    }
}
