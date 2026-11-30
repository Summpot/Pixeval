use super::scoped_write::{self, Collision};
use crate::document_export::Export;
use std::{
    ffi::{CStr, CString, OsStr, c_char, c_int, c_void},
    os::unix::ffi::OsStrExt,
    path::Path,
};
use tokio::sync::oneshot;

unsafe extern "C" {
    fn pixeval_pick_folder(
        ctx: *mut c_void,
        reply: extern "C" fn(*mut c_void, c_int, *const c_char),
    );
    fn pixeval_folder_select(profile: *const c_char, bookmark: *const c_char) -> c_int;
    fn pixeval_folder_value(profile: *const c_char, automatic: c_int) -> *mut c_char;
    fn pixeval_folder_auto(profile: *const c_char, enabled: c_int) -> c_int;
    fn pixeval_folder_forget(profile: *const c_char);
    fn pixeval_folder_write(
        profile: *const c_char,
        ctx: *mut c_void,
        write: extern "C" fn(*mut c_void, *const c_char),
    ) -> c_int;
    fn free(allocation: *mut c_void);
}

fn key(profile: &str) -> Result<CString, String> {
    CString::new(profile).map_err(|_| "资料无效".into())
}

pub async fn pick() -> Result<Option<CString>, String> {
    type Choice = Result<Option<CString>, String>;
    extern "C" fn finished(ctx: *mut c_void, status: c_int, value: *const c_char) {
        // The picker retains its delegate and completes the request once, even on dismissal.
        let reply = unsafe { Box::from_raw(ctx.cast::<oneshot::Sender<Choice>>()) };
        let choice = match status {
            1 if !value.is_null() => Ok(Some(unsafe { CStr::from_ptr(value) }.to_owned())),
            0 => Ok(None),
            _ => Err("无法取得目录授权".into()),
        };
        let _ = reply.send(choice);
    }
    let (reply, result) = oneshot::channel::<Choice>();
    unsafe { pixeval_pick_folder(Box::into_raw(Box::new(reply)).cast(), finished) };
    result.await.map_err(|_| "系统目录选择器不可用")?
}

pub fn select(profile: &str, bookmark: CString) -> Result<(), String> {
    let ok = unsafe { pixeval_folder_select(key(profile)?.as_ptr(), bookmark.as_ptr()) };
    (ok != 0)
        .then_some(())
        .ok_or_else(|| "无法保存目录授权".into())
}

fn value(profile: &str, automatic: bool) -> Result<String, String> {
    let raw = unsafe { pixeval_folder_value(key(profile)?.as_ptr(), automatic.into()) };
    if raw.is_null() {
        return Err("无法读取目录授权".into());
    }
    let value = unsafe { CStr::from_ptr(raw) }.to_str().map(str::to_owned);
    unsafe { free(raw.cast()) };
    value.map_err(|_| "目录名称无效".into())
}

pub fn status(profile: &str) -> Result<String, String> {
    value(profile, false)
}
pub fn automatic_tree(profile: &str) -> Result<String, String> {
    value(profile, true)
}
pub fn set_automatic(profile: &str, enabled: bool) -> Result<(), String> {
    let ok = unsafe { pixeval_folder_auto(key(profile)?.as_ptr(), enabled.into()) };
    (ok != 0)
        .then_some(())
        .ok_or_else(|| "无法更改自动保存设置，请检查目录授权".into())
}
pub fn forget(profile: &str) -> Result<(), String> {
    unsafe { pixeval_folder_forget(key(profile)?.as_ptr()) };
    Ok(())
}

fn copy(profile: &str, source: Export, collision: Collision) -> Result<(String, bool), String> {
    struct Request {
        source: Export,
        collision: Collision,
        result: Option<std::io::Result<(String, bool)>>,
    }
    extern "C" fn write(ctx: *mut c_void, path: *const c_char) {
        // NSFileCoordinator calls the accessor synchronously within the scope.
        let request = unsafe { &mut *ctx.cast::<Request>() };
        let root = Path::new(OsStr::from_bytes(
            unsafe { CStr::from_ptr(path) }.to_bytes(),
        ));
        request.result = Some(scoped_write::save(
            root,
            &request.source.name,
            &mut request.source.source,
            request.collision,
        ));
    }
    let mut request = Request {
        source,
        collision,
        result: None,
    };
    let ok =
        unsafe { pixeval_folder_write(key(profile)?.as_ptr(), (&raw mut request).cast(), write) };
    if ok == 0 {
        return Err("无法访问导出目录，请检查授权并重试".into());
    }
    request
        .result
        .ok_or("未能写入授权目录")?
        .map_err(|e| format!("写入授权目录失败：{e}"))
}

pub fn publish(profile: &str, source: Export, overwrite: bool) -> Result<bool, String> {
    copy(
        profile,
        source,
        if overwrite {
            Collision::Replace
        } else {
            Collision::Keep
        },
    )
    .map(|(_, written)| written)
}
pub fn append(profile: &str, source: Export) -> Result<String, String> {
    copy(profile, source, Collision::Number).map(|(name, _)| name)
}
