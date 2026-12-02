use crate::android_host::app_class;
use nsh::{
    ComponentContext, Components, NativeComponent,
    jni::{
        JNIEnv,
        objects::{GlobalRef, JObject, JValue},
    },
};
use nsh_core::{Color, JsonValue};
use std::rc::Rc;

struct Icon(GlobalRef);

impl NativeComponent for Icon {
    fn view(&self) -> &GlobalRef {
        &self.0
    }

    fn set_prop(&mut self, env: &mut JNIEnv<'_>, name: &str, value: Option<&JsonValue>) {
        match name {
            "src" => {
                let url = value
                    .and_then(JsonValue::as_str)
                    .map(|url| env.new_string(url).map(JObject::from))
                    .transpose()
                    .expect("create icon asset URL")
                    .unwrap_or_default();
                env.call_method(
                    self.0.as_obj(),
                    "setAsset",
                    "(Ljava/lang/String;)V",
                    &[JValue::Object(&url)],
                )
                .expect("load packaged Android vector");
            }
            "tintColor" => {
                let rgba = value
                    .and_then(JsonValue::as_str)
                    .and_then(Color::parse)
                    .unwrap_or(Color::BLACK);
                let argb = rgba.0.rotate_right(8) as i32;
                env.call_method(self.0.as_obj(), "setInk", "(I)V", &[JValue::Int(argb)])
                    .expect("apply icon tint");
            }
            _ => {}
        }
    }
}

pub fn register(components: &Components) {
    components.register(
        "pixeval.vector-icon",
        Rc::new(|context: ComponentContext| {
            let view = context
                .with_env(|env| {
                    let class = app_class(env, "io.github.pixeval.mobile.PixevalVectorIcon")?;
                    let view = env.new_object(
                        class,
                        "(Landroid/content/Context;)V",
                        &[JValue::Object(context.android_context().as_obj())],
                    )?;
                    env.new_global_ref(view)
                })
                .expect("create packaged Android vector icon");
            Box::new(Icon(view))
        }),
    );
}
