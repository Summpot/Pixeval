use std::{fs::File, io::BufReader, path::Path};

use image::{
    AnimationDecoder, Frame, Rgba, RgbaImage,
    codecs::{gif::GifDecoder, png::PngDecoder, webp::WebPDecoder},
};
use pixeval_media::{UgoiraFormat, synthesize_ugoira_from_frames};

#[test]
fn concurrent_exports_publish_complete_files_and_leave_siblings_alone() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("nested").join("动画.gif");
    std::fs::create_dir(target.parent().unwrap()).unwrap();
    let sibling = target.with_extension("gif.pixevaltmp");
    std::fs::write(&sibling, b"existing sibling").unwrap();
    let start = std::sync::Barrier::new(2);
    std::thread::scope(|threads| {
        for shade in [32, 224] {
            let (target, start) = (&target, &start);
            let frame = dir.path().join(format!("{shade}.png"));
            RgbaImage::from_pixel(32, 32, Rgba([shade, shade, shade, 255]))
                .save(&frame)
                .unwrap();
            threads.spawn(move || {
                start.wait();
                synthesize_ugoira_from_frames(
                    vec![frame.display().to_string(); 3],
                    target.display().to_string(),
                    UgoiraFormat::Gif,
                    vec![100; 3],
                )
                .unwrap();
            });
        }
    });
    let frames = decode(&target, UgoiraFormat::Gif);
    assert_eq!(frames.len(), 3);
    let pixel = frames[0].buffer().get_pixel(0, 0);
    assert!([32, 224].contains(&pixel[0]));
    assert!(
        frames
            .iter()
            .all(|frame| frame.buffer().get_pixel(0, 0) == pixel)
    );
    assert_eq!(std::fs::read(sibling).unwrap(), b"existing sibling");
    assert_eq!(
        std::fs::read_dir(target.parent().unwrap()).unwrap().count(),
        2
    );
}

fn decode(path: &Path, format: UgoiraFormat) -> Vec<Frame> {
    let file = BufReader::new(File::open(path).unwrap());
    match format {
        UgoiraFormat::Gif => GifDecoder::new(file).unwrap().into_frames(),
        UgoiraFormat::Apng => PngDecoder::new(file).unwrap().apng().unwrap().into_frames(),
        UgoiraFormat::Webp => WebPDecoder::new(file).unwrap().into_frames(),
        _ => unreachable!(),
    }
    .collect_frames()
    .unwrap()
}

#[test]
fn animated_outputs_reopen_with_source_pixels_frame_order_and_long_delays() {
    let dir = tempfile::tempdir().unwrap();
    let mut paths = vec![];
    for (index, name) in ["z.png", "a.png", "m.png"].iter().enumerate() {
        let p = dir.path().join(name);
        let mut image = RgbaImage::from_pixel(2, 2, Rgba([0, 0, 0, 0]));
        image.put_pixel(0, 0, Rgba([255, 0, 0, if index == 1 { 0 } else { 255 }]));
        image.put_pixel(
            1,
            1,
            Rgba([
                0,
                if index == 1 { 255 } else { 0 },
                if index == 2 { 255 } else { 0 },
                255,
            ]),
        );
        image.save(&p).unwrap();
        paths.push(p.display().to_string());
    }
    let delays = [80, 140, 70700];
    for (ext, format) in [
        ("gif", UgoiraFormat::Gif),
        ("png", UgoiraFormat::Apng),
        ("webp", UgoiraFormat::Webp),
    ] {
        let output = dir.path().join(format!("result.{ext}"));
        synthesize_ugoira_from_frames(
            paths.clone(),
            output.display().to_string(),
            format,
            delays.to_vec(),
        )
        .unwrap();
        let frames = decode(&output, format);
        assert_eq!(frames.len(), 3, "{ext}");
        for (index, frame) in frames.iter().enumerate() {
            let (num, den) = frame.delay().numer_denom_ms();
            assert_eq!(
                u64::from(num),
                u64::from(delays[index]) * u64::from(den),
                "{ext} frame {index}"
            );
            assert_eq!(
                frame.buffer().get_pixel(0, 0)[3],
                if index == 1 { 0 } else { 255 },
                "{ext}"
            );
            let color = frame.buffer().get_pixel(1, 1);
            assert_eq!(
                color.0,
                [
                    0,
                    if index == 1 { 255 } else { 0 },
                    if index == 2 { 255 } else { 0 },
                    255
                ],
                "{ext}"
            );
        }
        let unsupported = match format {
            UgoiraFormat::Gif => 655360,
            UgoiraFormat::Apng => 65537,
            UgoiraFormat::Webp => 1 << 24,
            _ => unreachable!(),
        };
        let previous = std::fs::read(&output).unwrap();
        assert!(
            synthesize_ugoira_from_frames(
                paths.clone(),
                output.display().to_string(),
                format,
                vec![80, 140, unsupported]
            )
            .is_err()
        );
        assert_eq!(std::fs::read(&output).unwrap(), previous);
    }
}
