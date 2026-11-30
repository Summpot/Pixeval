use nsh::{
    self as android,
    jni::{
        JNIEnv,
        errors::Result as JniResult,
        objects::{JClass, JObject, JString, JValue},
    },
};
use pixeval_download::plan::DownloadFormatEncoder;
use pixeval_native::app::mobile::MobileRuntime;
use std::sync::OnceLock;

fn helper<'a>(env: &mut JNIEnv<'a>) -> JniResult<JClass<'a>> {
    // Rust download workers use the application's class loader on their attached JVM thread.
    let ctx = unsafe { JObject::from_raw(ndk_context::android_context().context().cast()) };
    let loader = env
        .call_method(&ctx, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let name = env.new_string("io.github.pixeval.mobile.PixevalMp4")?;
    let class = env
        .call_method(
            loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&name)],
        )?
        .l()?;
    Ok(JClass::from(class))
}

pub(super) fn configure(runtime: &MobileRuntime) {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    if *AVAILABLE.get_or_init(|| {
        android::with_env(|env| {
            let class = helper(env)?;
            env.call_static_method(class, "available", "()Z", &[])?.z()
        })
        .unwrap_or(false)
    }) {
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
        if extension != "mp4" {
            return "Android 编码器仅支持 MP4".into();
        }
        let Ok(count) = i32::try_from(frames.len()) else {
            return "动画帧数超出范围".into();
        };
        if frames.len() != delays.len() {
            return "帧数与时长不匹配".into();
        }
        android::with_env(|env| {
            let class = helper(env)?;
            let files = env.new_object_array(count, "java/lang/String", JObject::null())?;
            for (i, path) in frames.iter().enumerate() {
                let string = env.auto_local(env.new_string(path)?);
                env.set_object_array_element(&files, i as i32, &string)?;
            }
            let times = env.new_long_array(count)?;
            env.set_long_array_region(
                &times,
                0,
                &delays.into_iter().map(i64::from).collect::<Vec<_>>(),
            )?;
            let output = env.new_string(destination)?;
            let value = env
                .call_static_method(
                    class,
                    "encode",
                    "([Ljava/lang/String;[JLjava/lang/String;)Ljava/lang/String;",
                    &[
                        JValue::Object(&files),
                        JValue::Object(&times),
                        JValue::Object(&output),
                    ],
                )?
                .l()?;
            let result: String = env.get_string(&JString::from(value))?.into();
            Ok(result)
        })
        .unwrap_or_else(|_| "Android 视频编码器不可用".into())
    }

    fn encode_static_image(&self, _: String, _: String, _: String) -> String {
        "Android MP4 编码器不处理静态图".into()
    }
    fn encode_novel(&self, _: String, _: Vec<String>, _: String, _: String) -> String {
        "Android MP4 编码器不处理小说".into()
    }
}
