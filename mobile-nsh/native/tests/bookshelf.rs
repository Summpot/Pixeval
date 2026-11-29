mod common;

use nsh_core::{ImageData, picker::PickedFile};
use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use pixeval_novel::{NovelEpubMetadataDto, build_epub_from_text};
use serde_json::json;
use std::fs;
use std::io::{Cursor, Seek, SeekFrom, Write};

#[test]
fn completed_private_books_open_in_the_readers_and_share_imported_progress() {
    let root = tempfile::tempdir().unwrap();
    let path = |name: &str| root.path().join(name).display().to_string();
    let runtime = MobileRuntime::open(MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    })
    .unwrap();
    let comic = path("downloads/42.cbz");
    // File-backed books may exceed the picker's limit. A sparse prefix
    // exercises the large archive without generating large image fixtures.
    let mut archive = fs::File::create(&comic).unwrap();
    archive.seek(SeekFrom::Start(64 * 1024 * 1024)).unwrap();
    let mut zip = zip::ZipWriter::new(archive);
    for n in 0..2 {
        let mut png = Cursor::new(Vec::new());
        image::RgbImage::from_pixel(40, 80, image::Rgb([n, 5, 10]))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        zip.start_file(
            format!("{n:04}.png"),
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(png.get_ref()).unwrap();
    }
    drop(zip.finish().unwrap());
    assert!(fs::metadata(&comic).unwrap().len() > 64 * 1024 * 1024);
    let epub = build_epub_from_text(
        NovelEpubMetadataDto {
            title: "书内标题".into(),
            ..Default::default()
        },
        "第一章[newpage]第二章".into(),
        Default::default(),
    )
    .unwrap();
    fs::write(path("downloads/43.epub"), &epub).unwrap();
    let history = runtime.storage().download();
    for (id, title, output, state, key, format) in [
        (
            42,
            "漫画成品",
            "downloads/42.<ext>",
            7,
            "Illustration",
            "Cbz",
        ),
        (43, "小说成品", "downloads/43.<ext>", 7, "Novel", "Epub"),
        (44, "已暂停", "downloads/44.<ext>", 3, "Illustration", "Cbz"),
        (45, "目录外作品", "45.<ext>", 7, "Illustration", "Cbz"),
    ] {
        let payload = json!({"id":id, "title":title, "user":{"id":1,"name":"作者","account":"artist"},
          "create_date":"2024-01-01T00:00:00Z","image_urls":{},"page_count":2});
        history
            .add_or_replace_download_history(
                id.to_string(),
                Some(format!("Mako.Model.{key}")),
                path(output),
                state,
                Some(format.into()),
                None,
                payload.to_string(),
            )
            .unwrap();
    }
    fs::write(path("45.cbz"), b"outside").unwrap();
    fs::write(path("downloads/44.cbz"), b"paused").unwrap();
    drop(runtime);
    let mut app = common::start(root.path());
    app.wait_for("选择小说文件").unwrap();
    let epub = ImageData::new(epub);
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "改名.epub",
            "application/epub+zip",
            epub.clone(),
        )]
    });
    app.press("选择小说文件").unwrap();
    app.wait_for("id:novel-page-0").unwrap();
    app.press("下一页").unwrap();
    app.wait_for("id:novel-page-1").unwrap();
    app.back().unwrap();
    app.press("已下载的书籍").unwrap();
    app.wait_for("漫画成品").unwrap();
    assert!(!app.screen().matches("目录外作品").unwrap());
    assert!(!app.screen().matches("已暂停").unwrap());
    app.press("小说成品").unwrap();
    app.wait_for("id:novel-page-1").unwrap();
    app.press("打开小说目录").unwrap();
    app.press("第 1 页 · Page 1").unwrap();
    app.wait_for("id:novel-page-0").unwrap();
    app.back().unwrap();
    app.press("漫画成品").unwrap();
    app.wait_for("第 2 页").unwrap();
    app.press("第 2 页").unwrap();
    app.wait_for("id:page-1").unwrap();
    app.back().unwrap();
    app.back().unwrap();
    app.wait_for("漫画成品").unwrap();
    fs::remove_file(&comic).unwrap();
    app.press("漫画成品").unwrap();
    app.wait_for("成品已移除或移动，请刷新书目").unwrap();
    app.press("刷新").unwrap();
    app.wait_for_gone("漫画成品", std::time::Duration::from_secs(3))
        .unwrap();
    app.wait_for("小说成品").unwrap();
    fs::remove_file(path("downloads/43.epub")).unwrap();
    app.press("刷新").unwrap();
    app.wait_for("暂无已下载的书籍").unwrap();
    assert_eq!(history.count_download_history().unwrap(), 4);
}
