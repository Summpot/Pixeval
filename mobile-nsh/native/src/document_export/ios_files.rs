use super::Export;
use std::{fs::File, path::Path};

// Files takes the proposed name from the source URL. Keep a private snapshot
// alive while the picker is open, including after cancellation of the UI task.
fn stage(mut export: Export) -> Result<tempfile::TempDir, String> {
    if Path::new(&export.name).file_name().and_then(|s| s.to_str()) != Some(export.name.as_str()) {
        return Err("文件名无效".into());
    }
    let directory = tempfile::Builder::new()
        .prefix("pixeval-export-")
        .tempdir()
        .map_err(|_| "无法暂存文件")?;
    let mut copy =
        File::create_new(directory.path().join(export.name)).map_err(|_| "无法暂存文件")?;
    std::io::copy(&mut export.source, &mut copy).map_err(|_| "无法暂存文件，请检查剩余空间")?;
    Ok(directory)
}

#[cfg(target_os = "ios")]
pub(super) async fn save_document(owner: u64, export: Export) -> Result<bool, String> {
    use crate::accounts::{edit_profile, epoch};
    use std::ffi::{CString, c_char, c_int, c_void};
    use tokio::sync::oneshot;
    struct Request {
        _directory: tempfile::TempDir,
        reply: oneshot::Sender<c_int>,
    }
    unsafe extern "C" {
        fn pixeval_export_document(
            path: *const c_char,
            ctx: *mut c_void,
            reply: extern "C" fn(*mut c_void, c_int),
        );
    }
    extern "C" fn finished(ctx: *mut c_void, result: c_int) {
        let request = unsafe { Box::from_raw(ctx.cast::<Request>()) };
        let _ = request.reply.send(result);
    }
    let name = export.name.clone();
    let directory = edit_profile(owner, move |_| stage(export)).await?;
    let path = CString::new(directory.path().join(name).as_os_str().as_encoded_bytes())
        .map_err(|_| "文件路径无效")?;
    if epoch() != owner {
        return Err("资料已切换".into());
    }
    let (reply, result) = oneshot::channel();
    let request = Box::new(Request {
        _directory: directory,
        reply,
    });
    unsafe { pixeval_export_document(path.as_ptr(), Box::into_raw(request).cast(), finished) };
    match result.await {
        Ok(1) => Ok(true),
        Ok(0) => Ok(false),
        _ => Err("系统文件选择器不可用，请重试".into()),
    }
}

#[cfg(test)]
#[test]
fn files_picker_keeps_original_name_and_bytes_until_dismissed() {
    let original = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(original.path(), b"original bytes").unwrap();
    let export = |name: &str| Export {
        name: name.into(),
        source: File::open(original.path()).unwrap(),
    };
    assert!(stage(export("../outside")).is_err());
    let directory = stage(export("第 2 章.epub")).unwrap();
    let file = directory.path().join("第 2 章.epub");
    std::fs::write(original.path(), b"changed").unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), b"original bytes");
    drop(directory);
    assert!(!file.exists());
}
