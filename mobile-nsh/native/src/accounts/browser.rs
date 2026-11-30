use nsh_core::prelude::*;

#[derive(Clone)]
struct Cancel(tokio::sync::watch::Sender<()>);

impl Default for Cancel {
    fn default() -> Self {
        Self(tokio::sync::watch::channel(()).0)
    }
}

pub(super) fn cancel() {
    global::<Cancel>().get_untracked().0.send_replace(());
    #[cfg(target_os = "ios")]
    nsh_oauth2::close_auth_session();
}

pub(super) async fn open(url: String) -> Result<Option<String>, String> {
    let mut stopped = global::<Cancel>().get_untracked().0.subscribe();
    tokio::select! {
        biased;
        _ = stopped.changed() => Ok(None),
        result = platform(url) => result,
    }
}

#[cfg(target_os = "ios")]
async fn platform(url: String) -> Result<Option<String>, String> {
    use nsh_oauth2::{AuthSessionOutcome, AuthSessionRequest};
    match nsh_oauth2::open_auth_session(AuthSessionRequest::new(url, "pixiv").ephemeral(true)).await
    {
        Ok(AuthSessionOutcome::Completed(callback)) => Ok(Some(callback)),
        Ok(_) => Ok(None),
        Err(_) => Err("无法打开系统授权会话".into()),
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
async fn platform(_: String) -> Result<Option<String>, String> {
    Err("此宿主未提供移动系统授权会话".into())
}

#[cfg(target_os = "android")]
async fn platform(url: String) -> Result<Option<String>, String> {
    use nsh::activity;
    use nsh::jni::objects::{JObject, JString, JValue};

    // AndroidX Auth Tab returns the URI in the result of the specific activity
    // launched here. The app does not register a device-wide Pixiv scheme.
    let pending = nsh::with_env(|env| {
        let target = env.new_string(url)?;
        let uri = env
            .call_static_method(
                "android/net/Uri",
                "parse",
                "(Ljava/lang/String;)Landroid/net/Uri;",
                &[JValue::Object(&target)],
            )?
            .l()?;
        let action = env.new_string("android.intent.action.VIEW")?;
        let intent = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;Landroid/net/Uri;)V",
            &[JValue::Object(&action), JValue::Object(&uri)],
        )?;
        let category = env.new_string("android.intent.category.BROWSABLE")?;
        env.call_method(
            &intent,
            "addCategory",
            "(Ljava/lang/String;)Landroid/content/Intent;",
            &[JValue::Object(&category)],
        )?;
        let extras = env.new_object("android/os/Bundle", "()V", &[])?;
        let session = env.new_string("android.support.customtabs.extra.SESSION")?;
        env.call_method(
            &extras,
            "putBinder",
            "(Ljava/lang/String;Landroid/os/IBinder;)V",
            &[JValue::Object(&session), JValue::Object(&JObject::null())],
        )?;
        let launch = env.new_string("androidx.browser.auth.extra.LAUNCH_AUTH_TAB")?;
        env.call_method(
            &extras,
            "putBoolean",
            "(Ljava/lang/String;Z)V",
            &[JValue::Object(&launch), JValue::Bool(1)],
        )?;
        let redirect = env.new_string("androidx.browser.auth.extra.REDIRECT_SCHEME")?;
        let scheme = env.new_string("pixiv")?;
        env.call_method(
            &extras,
            "putString",
            "(Ljava/lang/String;Ljava/lang/String;)V",
            &[JValue::Object(&redirect), JValue::Object(&scheme)],
        )?;
        env.call_method(
            &intent,
            "putExtras",
            "(Landroid/os/Bundle;)Landroid/content/Intent;",
            &[JValue::Object(&extras)],
        )?;
        type Launch = std::pin::Pin<
            Box<
                dyn Future<Output = Result<activity::ActivityResult, activity::ActivityError>>
                    + Send,
            >,
        >;
        let started: Launch = Box::pin(activity::start_for_result(env, &intent));
        Ok(started)
    })
    .map_err(|_| "无法启动 Android 授权标签页")?;
    let result = pending
        .await
        .map_err(|_| "系统未能打开授权标签页，请检查浏览器")?;
    if result.code == activity::RESULT_CANCELED {
        return Ok(None);
    }
    if result.code != activity::RESULT_OK {
        return Err("浏览器未完成授权".into());
    }
    let intent = result.data.ok_or("浏览器未返回授权结果")?;
    nsh::with_env(|env| {
        let uri = env
            .call_method(
                intent.as_obj(),
                "getDataString",
                "()Ljava/lang/String;",
                &[],
            )?
            .l()?;
        if uri.is_null() {
            return Ok(None);
        }
        let uri = JString::from(uri);
        Ok(Some(env.get_string(&uri)?.into()))
    })
    .map_err(|_| "无法读取浏览器授权结果".into())
}
