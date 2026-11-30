use pixeval_mako::UgoiraFrame;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs::File, path::Path};

#[derive(Serialize, Deserialize, PartialEq)]
struct Timing {
    frames: Vec<UgoiraFrame>,
}

pub(super) fn remove_files(archive: &str, metadata: &str) -> bool {
    [
        archive.to_owned(),
        metadata.to_owned(),
        format!("{archive}.pixevaldownloading"),
    ]
    .iter()
    .all(|file| {
        std::fs::remove_file(file)
            .map_or_else(|e| e.kind() == std::io::ErrorKind::NotFound, |_| true)
    })
}

pub(super) fn finish(
    archive: &str,
    metadata: &str,
    frames: &[UgoiraFrame],
    overwrite: bool,
) -> Result<(), String> {
    let file = File::open(archive).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("无效的 Ugoira ZIP：{e}"))?;
    if frames.is_empty() {
        return Err("Pixiv 未返回帧时序".into());
    }
    let mut names = HashSet::new();
    for frame in frames {
        if frame.delay <= 0 || !names.insert(&frame.file) {
            return Err("Pixiv 返回了无效或重复的帧".into());
        }
        let entry = zip
            .by_name(&frame.file)
            .map_err(|_| format!("ZIP 缺少帧：{}", frame.file))?;
        if !entry.is_file() || entry.size() == 0 {
            return Err(format!("无效的 ZIP 帧：{}", frame.file));
        }
    }
    let timing = Timing {
        frames: frames.to_vec(),
    };
    let path = Path::new(metadata);
    if !overwrite && path.exists() {
        let existing = File::open(path).map_err(|e| e.to_string())?;
        if serde_json::from_reader::<_, Timing>(existing).ok().as_ref() == Some(&timing) {
            return Ok(());
        }
        return Err("同名时序文件与此动图不同；已保留已有文件".into());
    }
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or("时序文件路径无效")?)
        .map_err(|e| e.to_string())?;
    serde_json::to_writer(&mut tmp, &timing).map_err(|e| e.to_string())?;
    if overwrite {
        tmp.persist(path)
    } else {
        tmp.persist_noclobber(path)
    }
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
#[test]
fn original_zip_and_non_alphabetic_timing_survive_planning_and_no_overwrite() {
    use super::kinds::{AfterDownload, build_illustration, fill_ugoira_frames, probe_paths};
    use pixeval_mako::{IllustContentType, Illustration, UgoiraMetadata, UgoiraZipUrls};
    use std::io::Write;
    let root = tempfile::tempdir().unwrap();
    let dest = root.path().join("风车.<ext>").display().to_string();
    let mut plan = build_illustration(
        &Illustration {
            illust_type: IllustContentType::Ugoira,
            ..Default::default()
        },
        "{}".into(),
        -1,
        dest,
        "OriginalZip".into(),
    );
    let api = UgoiraMetadata {
        zip_urls: UgoiraZipUrls {
            medium: "https://i.pximg.net/fixture.zip".into(),
        },
        frames: vec![
            UgoiraFrame {
                file: "z.png".into(),
                delay: 40,
            },
            UgoiraFrame {
                file: "a.png".into(),
                delay: 155,
            },
        ],
    };
    fill_ugoira_frames(&mut plan, "unused", &api);
    assert_eq!(plan.files.len(), 1);
    assert_eq!(plan.files[0].url, api.zip_urls.medium);
    assert_eq!(probe_paths(&plan).len(), 2);
    let AfterDownload::SaveUgoiraZip {
        archive,
        metadata,
        frames,
    } = &plan.after
    else {
        panic!()
    };
    let mut zip = zip::ZipWriter::new(File::create(archive).unwrap());
    for name in ["a.png", "z.png"] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"original frame").unwrap();
    }
    zip.finish().unwrap();
    let raw = std::fs::read(archive).unwrap();
    finish(archive, metadata, frames, false).unwrap();
    finish(archive, metadata, frames, false).unwrap();
    assert_eq!(
        serde_json::from_reader::<_, Timing>(File::open(metadata).unwrap())
            .unwrap()
            .frames,
        api.frames
    );
    assert_eq!(std::fs::read(archive).unwrap(), raw);
    std::fs::write(metadata, b"existing user file").unwrap();
    assert!(finish(archive, metadata, frames, false).is_err());
    assert_eq!(std::fs::read(metadata).unwrap(), b"existing user file");
    assert!(
        finish(
            archive,
            metadata,
            &[UgoiraFrame {
                file: "missing.png".into(),
                delay: 9
            }],
            true
        )
        .is_err()
    );
    assert_eq!(std::fs::read(metadata).unwrap(), b"existing user file");
    finish(archive, metadata, frames, true).unwrap();
    assert_eq!(std::fs::read(archive).unwrap(), raw);
}
