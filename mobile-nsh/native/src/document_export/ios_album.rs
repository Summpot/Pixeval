use super::Export;
use std::io::{Read, Seek};

// PhotoKit may read the file after the UI returns. Keep a private snapshot
// until its completion handler runs, even if the original download is removed.
fn snapshot(mut source: Export) -> Result<(tempfile::NamedTempFile, String), String> {
    let mut header = [0; 16];
    let length = source
        .source
        .read(&mut header)
        .map_err(|_| "无法读取图片")?;
    let suffix = match image::guess_format(&header[..length]) {
        Ok(image::ImageFormat::Jpeg) => ".jpg",
        Ok(image::ImageFormat::Png) => ".png",
        Ok(image::ImageFormat::WebP) => ".webp",
        _ => return Err("相册支持 JPEG、PNG 和 WebP 图片".into()),
    };
    source.source.rewind().map_err(|_| "无法读取图片")?;
    let mut file = tempfile::Builder::new()
        .prefix("pixeval-photo-")
        .suffix(suffix)
        .tempfile()
        .map_err(|_| "无法暂存图片")?;
    std::io::copy(&mut source.source, &mut file).map_err(|_| "无法暂存图片，请检查剩余空间")?;
    Ok((file, source.name))
}

#[cfg(target_os = "ios")]
pub(super) async fn save(path: String) -> Result<(), String> {
    use super::{edit_profile, epoch, open_source, share_root};
    use std::{
        ffi::{CString, c_char, c_int, c_void},
        path::Path,
    };
    use tokio::sync::oneshot;
    struct Request {
        reply: oneshot::Sender<bool>,
        _snapshot: Option<tempfile::NamedTempFile>,
    }
    type Reply = extern "C" fn(*mut c_void, c_int);
    unsafe extern "C" {
        fn pixeval_photo_access(ctx: *mut c_void, reply: Reply);
        fn pixeval_photo_add(
            path: *const c_char,
            name: *const c_char,
            ctx: *mut c_void,
            reply: Reply,
        );
    }
    extern "C" fn complete(ctx: *mut c_void, yes: c_int) {
        // Each PhotoKit invocation calls its completion exactly once.
        let request = unsafe { Box::from_raw(ctx.cast::<Request>()) };
        let _ = request.reply.send(yes != 0);
    }
    let owner = epoch();
    let shared = share_root()?;
    let (tx, rx) = oneshot::channel::<bool>();
    let permission = Box::new(Request {
        reply: tx,
        _snapshot: None,
    });
    unsafe {
        pixeval_photo_access(Box::into_raw(permission).cast(), complete);
    }
    if !rx.await.unwrap_or(false) {
        return Err("未获相册写入权限".into());
    }
    let (file, name) = edit_profile(owner, move |rt| {
        snapshot(open_source(
            Path::new(&path),
            Path::new(&rt.directories().downloads),
            &shared,
        )?)
    })
    .await?;
    if owner != epoch() {
        return Err("资料已切换".into());
    }
    let filename = CString::new(name).map_err(|_| "文件名无效")?;
    let path =
        CString::new(file.path().as_os_str().as_encoded_bytes()).map_err(|_| "文件路径无效")?;
    let (tx, rx) = oneshot::channel::<bool>();
    let request = Box::new(Request {
        reply: tx,
        _snapshot: Some(file),
    });
    unsafe {
        pixeval_photo_add(
            path.as_ptr(),
            filename.as_ptr(),
            Box::into_raw(request).cast(),
            complete,
        );
    }
    if !rx.await.unwrap_or(false) {
        return Err("写入相册失败，请检查剩余空间或使用系统分享".into());
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn photo_snapshot_preserves_source_bytes_and_name_and_rejects_non_images() {
    use std::io::Write;
    let mut source = tempfile::NamedTempFile::new().unwrap();
    source.write_all(b"\x89PNG\r\n\x1a\nfixture bytes").unwrap();
    let export = || Export {
        source: std::fs::File::open(source.path()).unwrap(),
        name: "作品.png".into(),
    };
    let (photo, name) = snapshot(export()).unwrap();
    std::fs::write(source.path(), b"plain text").unwrap();
    assert_eq!(
        std::fs::read(photo.path()).unwrap(),
        b"\x89PNG\r\n\x1a\nfixture bytes"
    );
    assert_eq!(name, "作品.png");
    assert!(snapshot(export()).is_err());
}
