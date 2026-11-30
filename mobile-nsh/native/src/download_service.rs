use pixeval_native::app::mobile::MobileRuntime;

/// Keeps a user-started transfer eligible for Android's data-sync service
/// between accepting the command and publishing its first queue state.
pub(super) struct Preparation {
    #[cfg(target_os = "android")]
    generation: Option<i64>,
}

pub(super) fn prepare(rt: &MobileRuntime, start: bool) -> Result<Preparation, String> {
    #[cfg(target_os = "android")]
    {
        android::prepare(rt, start)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (rt, start);
        Ok(Preparation {})
    }
}

#[cfg(target_os = "android")]
pub(super) mod android {
    use super::*;
    use crate::android_host::app_class;
    use nsh::jni::{
        JNIEnv, NativeMethod,
        objects::{JClass, JObject, JValue},
        sys::{jint, jlong},
    };
    use std::sync::{Arc, Mutex, Weak};
    const CLASS: &str = "io.github.pixeval.mobile.PixevalDownloadService";
    static SESSION: Mutex<(i64, Weak<MobileRuntime>)> = Mutex::new((0, Weak::new()));

    pub(in crate::download_service) fn prepare(
        rt: &MobileRuntime,
        start: bool,
    ) -> Result<Preparation, String> {
        if !start {
            return Ok(Preparation { generation: None });
        }
        let generation = {
            let current = SESSION.lock().unwrap();
            if !std::ptr::eq(current.1.as_ptr(), rt) {
                return Err("下载资料已切换".into());
            }
            current.0
        };
        nsh::with_env(|env| {
            let class = app_class(env, CLASS)?;
            env.register_native_methods(
                &class,
                &[
                    NativeMethod {
                        name: "activeCount".into(),
                        sig: "(J)I".into(),
                        fn_ptr: active as *mut _,
                    },
                    NativeMethod {
                        name: "checkpoint".into(),
                        sig: "(J)V".into(),
                        fn_ptr: checkpoint as *mut _,
                    },
                ],
            )?;
            let context =
                unsafe { JObject::from_raw(ndk_context::android_context().context().cast()) };
            let language = env.new_string(rt.preferences().language)?;
            env.call_static_method(
                class,
                "begin",
                "(Landroid/content/Context;JLjava/lang/String;)Z",
                &[
                    JValue::Object(&context),
                    JValue::Long(generation),
                    JValue::Object(&language),
                ],
            )?
            .z()
        })
        .ok()
        .filter(|ok| *ok)
        .ok_or("请在 Pixeval 前台重新开始下载")?;
        Ok(Preparation {
            generation: Some(generation),
        })
    }

    pub(crate) fn install(rt: &Arc<MobileRuntime>) {
        let mut current = SESSION.lock().unwrap();
        current.0 = current.0.wrapping_add(1);
        current.1 = Arc::downgrade(rt);
    }

    fn session(generation: i64) -> Option<Arc<MobileRuntime>> {
        let current = SESSION.lock().ok()?;
        (current.0 == generation)
            .then(|| current.1.upgrade())
            .flatten()
    }

    extern "system" fn active(_: JNIEnv<'_>, _: JClass<'_>, generation: jlong) -> jint {
        session(generation).map_or(0, |rt| {
            let downloads = rt.downloads().ongoing_work_count();
            let syncing = rt.subscriptions().is_sync_in_progress()
                || rt.subscriptions().get_pending_count() > 0;
            downloads.max(usize::from(syncing)).min(i32::MAX as usize) as i32
        })
    }

    extern "system" fn checkpoint(_: JNIEnv<'_>, _: JClass<'_>, generation: jlong) {
        if let Some(rt) = session(generation) {
            rt.suspend();
        }
    }

    impl Drop for Preparation {
        fn drop(&mut self) {
            if let Some(generation) = self.generation {
                let _ = nsh::with_env(|env| {
                    let class = app_class(env, CLASS)?;
                    env.call_static_method(class, "prepared", "(J)V", &[JValue::Long(generation)])?
                        .v()
                });
            }
        }
    }
}
