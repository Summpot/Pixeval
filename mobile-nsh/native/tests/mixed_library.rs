mod common;

use image::{ImageFormat, Rgb, RgbImage};
use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use pixeval_novel::{NovelEpubMetadataDto, build_epub_from_text};
use serde_json::json;
use std::{fs, io::Cursor};

#[test]
fn mixed_downloads_open_from_one_flow_and_return_to_the_selected_card() {
    let root = tempfile::tempdir().unwrap();
    let path = |s: &str| root.path().join(s).display().to_string();
    let runtime = MobileRuntime::open(MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    })
    .unwrap();
    let history = runtime.storage().download();
    for (id, title, dest, key, kind, format) in [
        (
            11,
            "长图成品",
            "downloads/11.png",
            "Illustration",
            "illust",
            "Original",
        ),
        (
            12,
            "帧目录成品",
            "downloads/12.<ext>",
            "Illustration",
            "ugoira",
            "Original",
        ),
        (
            13,
            "本地带图小说",
            "downloads/13.<ext>",
            "Novel",
            "novel",
            "Epub",
        ),
        (
            14,
            "ZIP 动图成品",
            "downloads/14.<ext>",
            "Illustration",
            "ugoira",
            "OriginalZip",
        ),
    ] {
        let payload = json!({"id":id,"title":title,"type":kind,
            "user":{"id":9,"name":"作者","account":"artist"},
            "image_urls":{},"create_date":"2024-01-01T00:00:00Z","page_count":1});
        history
            .add_or_replace_download_history(
                id.to_string(),
                Some(format!("Mako.Model.{key}")),
                path(dest),
                7,
                Some(format.into()),
                None,
                payload.to_string(),
            )
            .unwrap();
    }
    let mut png = Cursor::new(Vec::new());
    RgbImage::from_pixel(12, 120, Rgb([25, 65, 190]))
        .write_to(&mut png, ImageFormat::Png)
        .unwrap();
    let png = png.into_inner();
    fs::write(path("downloads/11.png"), &png).unwrap();
    {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(fs::File::create(path("downloads/14.zip")).unwrap());
        for name in ["二.png", "一.png"] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&png).unwrap();
        }
        zip.finish().unwrap();
        fs::write(
            path("downloads/14.zip.ugoira.json"),
            r#"{"frames":[{"file":"一.png","delay":300},{"file":"二.png","delay":600}]}"#,
        )
        .unwrap();
    }
    fs::create_dir(path("downloads/12")).unwrap();
    fs::write(
        path("downloads/12/intervals in milliseconds.csv"),
        "300,600",
    )
    .unwrap();
    for index in [1, 0] {
        fs::write(path(&format!("downloads/12/{index}.png")), &png).unwrap();
    }
    let epub = build_epub_from_text(
        NovelEpubMetadataDto {
            title: "本地带图小说".into(),
            ..Default::default()
        },
        "[chapter:海边][uploadimage:42]正文".into(),
        [("42.png".into(), png)].into_iter().collect(),
    )
    .unwrap();
    fs::write(path("downloads/13.epub"), epub).unwrap();
    drop(runtime);

    let mut app = common::start(root.path());
    common::open_downloads(&mut app);
    app.press("本地作品流").unwrap();
    app.wait_for("共 4 件作品").unwrap();
    for (title, reader) in [
        ("本地带图小说", "第 1 页正文"),
        ("帧目录成品", "暂停"),
        ("ZIP 动图成品", "暂停"),
        ("长图成品", "id:reader-mode"),
    ] {
        let label = format!("阅读《{title}》");
        app.wait_for(&label).unwrap();
        let anchor = app.screen().layout(&label).unwrap().unwrap().bounds;
        app.press(&label).unwrap();
        app.wait_for(reader).unwrap();
        if title == "帧目录成品" || title == "ZIP 动图成品" {
            app.press("暂停").unwrap();
            app.press("从头播放").unwrap();
            app.wait_for("第 1 / 2 帧 · 共 900 毫秒").unwrap();
        }
        app.back().unwrap();
        app.wait_for(&label).unwrap();
        assert_eq!(app.screen().layout(&label).unwrap().unwrap().bounds, anchor);
    }
}
