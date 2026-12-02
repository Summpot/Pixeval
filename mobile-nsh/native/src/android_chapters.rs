use crate::android_host::app_class;
use nsh::{
    ComponentContext, Components, NativeComponent,
    jni::{
        JNIEnv, NativeMethod,
        errors::Result as JniResult,
        objects::{GlobalRef, JClass, JObject, JString, JValue},
        sys::{jint, jlong},
    },
};
use nsh_core::{Color, JsonValue};
use std::{
    collections::HashMap,
    rc::Rc,
    sync::{
        LazyLock, Mutex, OnceLock,
        atomic::{AtomicI64, Ordering},
    },
};

// Java sends user actions with an opaque per-view identity. Removing it on destruction
// prevents late Android events from addressing an unrelated view or a reopened book.
static NEXT: AtomicI64 = AtomicI64::new(1);
static ACTIVE: LazyLock<Mutex<HashMap<i64, ComponentContext>>> = LazyLock::new(Default::default);
static REGISTERED: OnceLock<()> = OnceLock::new();

extern "system" fn choose(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    handle: jlong,
    identity: JString<'_>,
    page: jint,
) {
    let ctx = ACTIVE
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(&handle)
        .cloned();
    if let Some(context) = ctx
        && let Ok(identity) = env.get_string(&identity)
        && page >= 0
    {
        let identity: String = identity.into();
        context.emit(
            "choose",
            serde_json::json!({"identity": identity, "page": page}),
        );
    }
}

struct ChapterList {
    view: GlobalRef,
    handle: i64,
}

impl ChapterList {
    fn model(&self, env: &mut JNIEnv<'_>, value: &JsonValue) -> JniResult<()> {
        let Some(labels) = value.get("labels").and_then(JsonValue::as_array) else {
            return Ok(());
        };
        let Some(identity) = value.get("identity").and_then(JsonValue::as_str) else {
            return Ok(());
        };
        let Some(page) = value.get("page").and_then(JsonValue::as_i64) else {
            return Ok(());
        };
        let labels_java = env.new_object_array(
            i32::try_from(labels.len()).expect("chapter count"),
            "java/lang/String",
            JObject::null(),
        )?;
        for (index, label) in labels.iter().enumerate() {
            let text = env.auto_local(env.new_string(label.as_str().unwrap_or_default())?);
            env.set_object_array_element(&labels_java, index as i32, &*text)?;
        }
        let identity = env.new_string(identity)?;
        env.call_method(
            self.view.as_obj(),
            "setChapters",
            "(Ljava/lang/String;[Ljava/lang/String;I)V",
            &[
                JValue::Object(&identity),
                JValue::Object(&labels_java),
                JValue::Int(page as i32),
            ],
        )?;
        Ok(())
    }

    fn appearance(&self, env: &mut JNIEnv<'_>, value: &JsonValue) -> JniResult<()> {
        let color = |name: &str| {
            value
                .get(name)
                .and_then(JsonValue::as_str)
                .and_then(Color::parse)
                .unwrap_or(Color::BLACK)
                .0
                .rotate_right(8) as i32
        };
        let scale = value
            .get("fontScale")
            .and_then(JsonValue::as_f64)
            .unwrap_or(1.) as f32;
        env.call_method(
            self.view.as_obj(),
            "setAppearance",
            "(IIIF)V",
            &[
                JValue::Int(color("foreground")),
                JValue::Int(color("selectedForeground")),
                JValue::Int(color("selectedBackground")),
                JValue::Float(scale),
            ],
        )?;
        Ok(())
    }

    fn remove_handle(&self) {
        ACTIVE
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&self.handle);
    }
}

impl Drop for ChapterList {
    fn drop(&mut self) {
        self.remove_handle();
    }
}

impl NativeComponent for ChapterList {
    fn view(&self) -> &GlobalRef {
        &self.view
    }
    fn set_prop(&mut self, env: &mut JNIEnv<'_>, name: &str, value: Option<&JsonValue>) {
        let Some(value) = value else { return };
        match name {
            "model" => self.model(env, value).expect("bind chapter model"),
            "appearance" => self
                .appearance(env, value)
                .expect("bind chapter appearance"),
            _ => {}
        }
    }
    fn destroy(&mut self, env: &mut JNIEnv<'_>) {
        self.remove_handle();
        let _ = env.call_method(self.view.as_obj(), "release", "()V", &[]);
    }
}

pub fn register(components: &Components) {
    components.register(
        "pixeval.chapter-list",
        Rc::new(|context: ComponentContext| {
            let handle = NEXT.fetch_add(1, Ordering::Relaxed);
            let view = context
                .with_env(|env| {
                    let class = app_class(env, "io.github.pixeval.mobile.PixevalChapterList")?;
                    if REGISTERED.get().is_none() {
                        env.register_native_methods(
                            &class,
                            &[NativeMethod {
                                name: "choose".into(),
                                sig: "(JLjava/lang/String;I)V".into(),
                                fn_ptr: choose as *mut _,
                            }],
                        )?;
                        let _ = REGISTERED.set(());
                    }
                    let view = env.new_object(
                        class,
                        "(Landroid/content/Context;J)V",
                        &[
                            JValue::Object(context.android_context().as_obj()),
                            JValue::Long(handle),
                        ],
                    )?;
                    env.new_global_ref(view)
                })
                .expect("create chapter list");
            ACTIVE
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .insert(handle, context);
            Box::new(ChapterList { view, handle })
        }),
    );
}
