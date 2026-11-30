mod automatic;
#[cfg(any(test, target_os = "ios"))]
mod scoped_write;
#[cfg(target_os = "ios")]
#[path = "export_folder/ios.rs"]
mod platform;
use crate::accounts::{edit_profile, epoch, share_root};
use nsh_core::prelude::*;
use pixeval_native::app::mobile::MobileRuntime;
use sha2::{Digest, Sha256};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct FolderStatus {
    pub profile: String,
    pub name: String,
    pub writable: bool,
    pub automatic: bool,
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct PublishedDownload {
    pub name: String,
    pub written: bool,
}

fn scope(rt: &MobileRuntime) -> String {
    hex::encode(Sha256::digest(rt.directories().data.as_bytes()))
}
fn owner(key: String) -> Result<u64, String> {
    key.parse().map_err(|_| "资料无效".into())
}
fn status(rt: &MobileRuntime, owner: u64) -> Result<FolderStatus, String> {
    let result = platform::status(&scope(rt))?;
    let writable = result.starts_with('+');
    Ok(FolderStatus {
        profile: owner.to_string(),
        name: result.get(1..).unwrap_or("").to_string(),
        writable,
        automatic: !platform::automatic_tree(&scope(rt))?.is_empty(),
    })
}

/// Uses the system directory grant saved for the active Pixeval profile.
#[module]
pub struct ExportFolder;

#[module]
impl ExportFolder {
    /// Reports whether the selected directory is still available for this profile.
    pub async fn read() -> Result<FolderStatus, String> {
        let owner = epoch();
        crate::runtime().await?;
        edit_profile(owner, move |rt| status(rt, owner)).await
    }
    /// Opts this profile in or out of saving completed files at its current tree.
    pub async fn set_automatic(profile: String, enabled: bool) -> Result<FolderStatus, String> {
        let owner = owner(profile)?;
        edit_profile(owner, move |rt| {
            platform::set_automatic(&scope(rt), enabled)?;
            status(rt, owner)
        })
        .await
    }
    /// Watches completed queue entries while Pixeval is in the foreground.
    pub fn observe_completed(listener: Callback<String>, cx: CallCx<'_>) -> Stop {
        automatic::observe(listener, cx)
    }
    /// Presents the directory picker. Cancellation preserves the previous selection.
    pub async fn choose(profile: String) -> Result<FolderStatus, String> {
        let owner = owner(profile)?;
        edit_profile(owner, |_| Ok(())).await?;
        let selected = platform::pick().await?;
        edit_profile(owner, move |rt| {
            if let Some(result) = selected {
                platform::select(&scope(rt), result)?;
            }
            status(rt, owner)
        })
        .await
    }
    /// Releases this profile's directory preference without changing its files.
    pub async fn forget(profile: String) -> Result<FolderStatus, String> {
        let owner = owner(profile)?;
        edit_profile(owner, move |rt| {
            platform::forget(&scope(rt))?;
            status(rt, owner)
        })
        .await
    }
    /// Copies a completed queue output to its macro-generated path inside the selected tree.
    pub async fn append_download(
        profile: String,
        id: String,
        file: String,
    ) -> Result<PublishedDownload, String> {
        let owner = owner(profile)?;
        let shared = share_root()?;
        edit_profile(owner, move |rt| {
            let path = crate::queue::completed_output(rt, &id, &file)?;
            let root = std::path::PathBuf::from(rt.directories().downloads)
                .canonicalize()
                .map_err(|_| "下载目录不可用")?;
            let relative = path.strip_prefix(&root).map_err(|_| "无效的下载路径")?;
            let mut source = crate::document_export::open_source(&path, &root, &shared)?;
            source.name = relative.to_str().ok_or("文件名无效")?.to_owned();
            let name = source.name.clone();
            let written = platform::publish(&scope(rt), source, rt.preferences().overwrite)?;
            Ok(PublishedDownload { name, written })
        })
        .await
    }

    /// Writes a new, uniquely named child from an active-profile file.
    pub async fn append(profile: String, path: String) -> Result<String, String> {
        let owner = owner(profile)?;
        let shared = share_root()?;
        edit_profile(owner, move |rt| {
            let source = crate::document_export::open_source(
                Path::new(&path),
                Path::new(&rt.directories().downloads),
                &shared,
            )?;
            platform::append(&scope(rt), source)
        })
        .await
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod platform {
    use crate::document_export::Export;
    fn unavailable<T>() -> Result<T, String> {
        Err("此宿主未提供 Android 授权目录".into())
    }
    pub fn status(_: &str) -> Result<String, String> {
        unavailable()
    }
    pub async fn pick() -> Result<Option<()>, String> {
        unavailable()
    }
    pub fn select(_: &str, _: ()) -> Result<(), String> {
        unavailable()
    }
    pub fn forget(_: &str) -> Result<(), String> {
        unavailable()
    }
    pub fn automatic_tree(_: &str) -> Result<String, String> {
        Ok(String::new())
    }
    pub fn set_automatic(_: &str, _: bool) -> Result<(), String> {
        unavailable()
    }
    pub fn publish(_: &str, _: Export, _: bool) -> Result<bool, String> {
        unavailable()
    }
    pub fn append(_: &str, _: Export) -> Result<String, String> {
        unavailable()
    }
}

#[cfg(target_os = "android")]
mod platform {
    use super::*;
    use crate::document_export::Export;
    use nsh::{
        activity,
        jni::{
            JNIEnv,
            errors::Result as JniResult,
            objects::{GlobalRef, JClass, JObject, JString, JValue},
        },
    };
    use std::{os::fd::AsRawFd, pin::Pin};

    fn bridge<'a>(env: &mut JNIEnv<'a>) -> JniResult<(JObject<'a>, JClass<'a>)> {
        // NSH keeps this process-wide Android application context alive.
        let ctx = unsafe { JObject::from_raw(ndk_context::android_context().context().cast()) };
        let loader = env
            .call_method(&ctx, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
            .l()?;
        let name = env.new_string("io.github.pixeval.mobile.PixevalFolder")?;
        let class = env
            .call_method(
                loader,
                "loadClass",
                "(Ljava/lang/String;)Ljava/lang/Class;",
                &[JValue::Object(&name)],
            )?
            .l()?;
        Ok((ctx, JClass::from(class)))
    }
    pub async fn pick() -> Result<Option<GlobalRef>, String> {
        type Picker = Pin<
            Box<
                dyn Future<Output = Result<activity::ActivityResult, activity::ActivityError>>
                    + Send,
            >,
        >;
        let pending = nsh::with_env(|env| {
            let (_, class) = bridge(env)?;
            let intent = env
                .call_static_method(class, "picker", "()Landroid/content/Intent;", &[])?
                .l()?;
            Ok(Box::pin(activity::start_for_result(env, &intent)) as Picker)
        })
        .map_err(|_| "无法打开目录选择器")?;
        let answer = pending.await.map_err(|_| "目录选择器未返回")?;
        match answer.code {
            activity::RESULT_CANCELED => Ok(None),
            activity::RESULT_OK => answer
                .data
                .map(Some)
                .ok_or_else(|| "目录选择器未返回授权".into()),
            _ => Err("未完成目录选择".into()),
        }
    }
    pub fn select(profile: &str, intent: GlobalRef) -> Result<(), String> {
        nsh::with_env(|env| {
            let (ctx, class) = bridge(env)?;
            let id = env.new_string(profile)?;
            env.call_static_method(
                class,
                "select",
                "(Landroid/content/Context;Ljava/lang/String;Landroid/content/Intent;)V",
                &[
                    JValue::Object(&ctx),
                    JValue::Object(&id),
                    JValue::Object(intent.as_obj()),
                ],
            )?
            .v()
        })
        .map_err(|_| "提供方未授予持久读写权限，请重新选择目录".into())
    }
    pub fn forget(profile: &str) -> Result<(), String> {
        nsh::with_env(|env| {
            let (ctx, class) = bridge(env)?;
            let id = env.new_string(profile)?;
            env.call_static_method(
                class,
                "forget",
                "(Landroid/content/Context;Ljava/lang/String;)V",
                &[JValue::Object(&ctx), JValue::Object(&id)],
            )?
            .v()
        })
        .map_err(|_| "无法解除目录授权".into())
    }
    pub fn status(profile: &str) -> Result<String, String> {
        nsh::with_env(|env| {
            let (ctx, class) = bridge(env)?;
            let id = env.new_string(profile)?;
            let value = env
                .call_static_method(
                    class,
                    "status",
                    "(Landroid/content/Context;Ljava/lang/String;)Ljava/lang/String;",
                    &[JValue::Object(&ctx), JValue::Object(&id)],
                )?
                .l()?;
            Ok(env.get_string(&JString::from(value))?.into())
        })
        .map_err(|_| "无法读取资料的目录授权".into())
    }
    pub fn automatic_tree(profile: &str) -> Result<String, String> {
        nsh::with_env(|env| {
            let (ctx, class) = bridge(env)?;
            let id = env.new_string(profile)?;
            let value = env
                .call_static_method(
                    class,
                    "automaticTree",
                    "(Landroid/content/Context;Ljava/lang/String;)Ljava/lang/String;",
                    &[JValue::Object(&ctx), JValue::Object(&id)],
                )?
                .l()?;
            Ok(env.get_string(&JString::from(value))?.into())
        })
        .map_err(|_| "无法读取自动保存设置".into())
    }
    pub fn set_automatic(profile: &str, enabled: bool) -> Result<(), String> {
        nsh::with_env(|env| {
            let (ctx, class) = bridge(env)?;
            let id = env.new_string(profile)?;
            env.call_static_method(
                class,
                "setAutomatic",
                "(Landroid/content/Context;Ljava/lang/String;Z)V",
                &[
                    JValue::Object(&ctx),
                    JValue::Object(&id),
                    JValue::Bool(enabled.into()),
                ],
            )?
            .v()
        })
        .map_err(|_| "无法更改自动保存设置，请检查目录授权".into())
    }
    pub fn publish(profile: &str, source: Export, overwrite: bool) -> Result<bool, String> {
        nsh::with_env(|env| {
            let (ctx, class) = bridge(env)?;
            let id = env.new_string(profile)?;
            let name = env.new_string(source.name)?;
            env.call_static_method(
                class,
                "publish",
                "(Landroid/content/Context;Ljava/lang/String;ILjava/lang/String;Z)Z",
                &[
                    JValue::Object(&ctx),
                    JValue::Object(&id),
                    JValue::Int(source.source.as_raw_fd()),
                    JValue::Object(&name),
                    JValue::Bool(overwrite.into()),
                ],
            )?
            .z()
        })
        .map_err(|_| "无法完整写入授权目录，请检查权限、剩余空间和提供方的重命名支持后重试".into())
    }
    pub fn append(profile: &str, source: Export) -> Result<String, String> {
        nsh::with_env(|env|{
            let (ctx,class)=bridge(env)?;let id=env.new_string(profile)?;let filename=env.new_string(source.name)?;
            let value=env.call_static_method(class,"append","(Landroid/content/Context;Ljava/lang/String;ILjava/lang/String;)Ljava/lang/String;",
                &[JValue::Object(&ctx),JValue::Object(&id),JValue::Int(source.source.as_raw_fd()),JValue::Object(&filename)])?.l()?;
            Ok(env.get_string(&JString::from(value))?.into())
        }).map_err(|_|"保存未完成，请检查授权目录的权限和剩余空间".into())
    }
}
