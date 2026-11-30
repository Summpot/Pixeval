use nsh::jni::{
    JNIEnv,
    errors::Result as JniResult,
    objects::{JClass, JObject, JValue},
};

pub(super) fn app_class<'a>(env: &mut JNIEnv<'a>, name: &str) -> JniResult<JClass<'a>> {
    // Rust download workers use the application's class loader on their attached JVM thread.
    let ctx = unsafe { JObject::from_raw(ndk_context::android_context().context().cast()) };
    let loader = env
        .call_method(&ctx, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let name = env.new_string(name)?;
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
