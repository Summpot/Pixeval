use pixeval_download::plan::DownloadFormatEncoder;
use pixeval_native::app::mobile::MobileRuntime;
use std::{
    ffi::{CString, c_char, c_int},
    sync::OnceLock,
};

unsafe extern "C" {
    fn pixeval_mp4_available() -> c_int;
    fn pixeval_mp4_encode(
        paths: *const *const c_char,
        delays: *const u32,
        count: usize,
        output: *const c_char,
    ) -> c_int;
}

pub(super) fn configure(runtime: &MobileRuntime) {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    if *AVAILABLE.get_or_init(|| unsafe { pixeval_mp4_available() != 0 }) {
        runtime.downloads().set_format_encoder(Some(Box::new(Mp4)));
    }
}

struct Mp4;
impl DownloadFormatEncoder for Mp4 {
    fn encode_animated(
        &self,
        frames: Vec<String>,
        delays: Vec<u32>,
        destination: String,
        extension: String,
    ) -> String {
        if extension != "mp4"
            || frames.is_empty()
            || frames.len() != delays.len()
            || delays.contains(&0)
        {
            return "MP4 的帧序列或时长无效".into();
        }
        let files: Result<Vec<_>, _> = frames.into_iter().map(CString::new).collect();
        let (Ok(files), Ok(output)) = (files, CString::new(destination)) else {
            return "MP4 的文件路径无效".into();
        };
        let paths: Vec<_> = files.iter().map(|path| path.as_ptr()).collect();
        // All strings and the timing array outlive the synchronous AVFoundation call.
        if unsafe {
            pixeval_mp4_encode(
                paths.as_ptr(),
                delays.as_ptr(),
                paths.len(),
                output.as_ptr(),
            )
        } != 0
        {
            String::new()
        } else {
            "无法写入 MP4，请检查动画帧、设备支持的分辨率和剩余空间".into()
        }
    }
    fn encode_static_image(&self, _: String, _: String, _: String) -> String {
        "iOS MP4 编码器不处理静态图".into()
    }
    fn encode_novel(&self, _: String, _: Vec<String>, _: String, _: String) -> String {
        "iOS MP4 编码器不处理小说".into()
    }
}
