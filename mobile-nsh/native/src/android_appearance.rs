use crate::{SystemAppearance, android_host::app_class};
use nsh::jni::{
    JNIEnv, NativeMethod,
    objects::{JClass, JIntArray, JObject, JValue},
    sys::jboolean,
};
use nsh_core::prelude::*;
use std::sync::LazyLock;
use tokio::sync::{oneshot, watch};

static CURRENT: LazyLock<watch::Sender<Option<SystemAppearance>>> =
    LazyLock::new(|| watch::channel(None).0);

extern "system" fn changed(env: JNIEnv, _: JClass, dark: jboolean, colors: JIntArray) {
    let mut argb = [0; 18];
    let tones = if env.get_array_length(&colors).ok() == Some(argb.len() as i32)
        && env.get_int_array_region(&colors, 0, &mut argb).is_ok()
    {
        argb.map(|v| format!("#{:06x}", v & 0x00ff_ffff)).into()
    } else {
        Vec::new()
    };
    let next = Some(SystemAppearance {
        dark: dark != 0,
        tones,
    });
    CURRENT.send_if_modified(|old| {
        if *old == next {
            return false;
        }
        *old = next;
        true
    });
}

pub(super) fn observe(listener: Callback<SystemAppearance>, cx: CallCx<'_>) -> Stop {
    let mut updates = CURRENT.subscribe();
    let installed = nsh::with_env(|env| {
        let class = app_class(env, "io.github.pixeval.mobile.PixevalAppearance")?;
        env.register_native_methods(
            &class,
            &[NativeMethod {
                name: "changed".into(),
                sig: "(Z[I)V".into(),
                fn_ptr: changed as *mut _,
            }],
        )?;
        let context = unsafe { JObject::from_raw(ndk_context::android_context().context().cast()) };
        env.call_static_method(
            class,
            "start",
            "(Landroid/content/Context;)V",
            &[JValue::Object(&context)],
        )?;
        Ok(())
    });
    if installed.is_err() {
        return Stop::new(|| {});
    }
    let (stop, mut stopped) = oneshot::channel();
    cx.start(async move {
        loop {
            if let Some(value) = updates.borrow_and_update().clone() {
                listener.post(value);
            }
            tokio::select! {
                _ = &mut stopped => break,
                changed = updates.changed() => if changed.is_err() {break;},
            }
        }
    });
    Stop::new(move || {
        let _ = stop.send(());
    })
}
