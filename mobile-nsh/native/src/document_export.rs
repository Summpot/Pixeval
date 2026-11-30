use crate::accounts::{edit_profile, epoch, share_root};
use nsh_core::prelude::*;
use std::fs::File;
use std::path::{Component, Path};

pub(super) struct Export {
    pub(super) source: File,
    pub(super) name: String,
}

pub(super) fn original_image(input: &Path, downloads: &Path, shares: &Path) -> Result<Vec<u8>, String> {
    let file = open_source(input, downloads, shares)?.source;
    let size = file.metadata().map_err(|_| "无法读取原图")?.len();
    crate::archive::read_image_bytes(file, size)
}

// Staged pages, account originals and exported settings all have a digest
// directory. The guest staging root also contains the other accounts' roots.
pub(super) fn open_source(input: &Path, downloads: &Path, shares: &Path) -> Result<Export, String> {
    let path = input
        .canonicalize()
        .map_err(|_| "待导出的文件已移除或移动")?;
    let downloaded = downloads
        .canonicalize()
        .is_ok_and(|root| path.starts_with(root));
    let staged = shares.canonicalize().ok().and_then(|root| {
        let mut parts = path.strip_prefix(root).ok()?.components();
        let Component::Normal(digest) = parts.next()? else {
            return None;
        };
        let digest = digest.to_str()?;
        Some(
            digest.len() == 64
                && digest.bytes().all(|c| c.is_ascii_hexdigit())
                && matches!(parts.next(), Some(Component::Normal(_)))
                && parts.next().is_none(),
        )
    });
    if !downloaded && staged != Some(true) {
        return Err("只可导出本资料内的文件".into());
    }
    let source = File::open(&path).map_err(|_| "无法读取导出源文件")?;
    if !source.metadata().is_ok_and(|meta| meta.is_file()) {
        return Err("请选择一个文件".into());
    }
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("文件名无效")?
        .to_owned();
    Ok(Export { source, name })
}

/// Exports a private file to the system document provider selected by the user.
#[module]
pub struct DocumentExport;
#[module]
impl DocumentExport {
    /// Publishes an original image to Pictures/Pixeval after the user's explicit action.
    pub async fn album(path: String) -> Result<(), String> {
        #[cfg(target_os = "android")]
        {
            save_to_album(path).await
        }
        #[cfg(target_os = "ios")]
        {
            ios_album::save(path).await
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let _ = path;
            Err("此宿主未提供系统相册写入".into())
        }
    }
    /// Copies the selected original image without passing its bytes through JS.
    pub async fn copy_image(path: String, sys: System) -> Result<(), String> {
        use base64::{Engine, engine::general_purpose::STANDARD};
        use std::io::Read;
        if !sys.access.allows_clipboard() {
            return Err("未获剪贴板访问权限".into());
        }
        let owner = epoch();
        let shared = share_root()?;
        let uri = edit_profile(owner, move |rt| {
            let input = open_source(
                Path::new(&path),
                Path::new(&rt.directories().downloads),
                &shared,
            )?;
            let max = crate::image_search::MAX_IMAGE;
            let size = input.source.metadata().map_err(|_| "无法读取原图")?.len();
            if size > max as u64 {
                return Err("图片超过 16 MiB，请使用系统分享".into());
            }
            let mut bytes = Vec::with_capacity(size as usize);
            input
                .source
                .take(max as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| "无法读取原图")?;
            if bytes.len() > max {
                return Err("图片超过 16 MiB，请使用系统分享".into());
            }
            let mime = match image::guess_format(&bytes) {
                Ok(image::ImageFormat::Png) => "image/png",
                Ok(image::ImageFormat::Jpeg) => "image/jpeg",
                Ok(image::ImageFormat::WebP) => "image/webp",
                _ => return Err("剪贴板支持 JPEG、PNG 和 WebP 图片".into()),
            };
            Ok(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
        })
        .await?;
        if owner != epoch() {
            return Err("资料已切换".into());
        }
        set_clipboard_image(uri);
        Ok(())
    }
    /// Returns false when the user dismisses the system picker.
    pub async fn save(path: String) -> Result<bool, String> {
        let owner = epoch();
        let shared = share_root()?;
        let export = edit_profile(owner, move |rt| {
            open_source(
                Path::new(&path),
                Path::new(&rt.directories().downloads),
                &shared,
            )
        })
        .await?;
        save_document(owner, export).await
    }
}

#[cfg(any(test, target_os = "ios"))]
mod ios_album;
#[cfg(any(test, target_os = "ios"))]
mod ios_files;
#[cfg(target_os = "ios")]
use ios_files::save_document;

#[cfg(target_os = "android")]
async fn save_to_album(path: String) -> Result<(), String> {
    use nsh::{
        jni::objects::{JClass, JObject, JValue},
        permissions::{self, Permission},
    };
    use std::{
        io::{Read, Seek},
        os::fd::AsRawFd,
    };
    let owner = epoch();
    let shared = share_root()?;
    let sdk = nsh::with_env(|env| {
        env.get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?
            .i()
    })
    .map_err(|_| "无法读取系统版本")?;
    if sdk <= 28 {
        let answer = permissions::request(&["android.permission.WRITE_EXTERNAL_STORAGE"])
            .await
            .map_err(|_| "无法请求相册权限")?;
        if answer.first() != Some(&Permission::Granted) {
            return Err("未获相册写入权限，可用“另存到文件”选择位置".into());
        }
    }
    edit_profile(owner, move |rt| {
        let mut item = open_source(
            Path::new(&path),
            Path::new(&rt.directories().downloads),
            &shared,
        )?;
        let mut header = [0; 32];
        let size = item.source.read(&mut header).map_err(|_| "无法读取图片")?;
        let mime = match image::guess_format(&header[..size]) {
            Ok(image::ImageFormat::Jpeg) => "image/jpeg",
            Ok(image::ImageFormat::Png) => "image/png",
            Ok(image::ImageFormat::WebP) => "image/webp",
            Ok(image::ImageFormat::Gif) => "image/gif",
            _ => return Err("相册仅接受 JPEG、PNG、WebP 或 GIF 图片".into()),
        };
        item.source.rewind().map_err(|_| "无法读取图片")?;
        nsh::with_env(|env| {
            // NSH owns this process-global Android application context.
            let ctx = unsafe { JObject::from_raw(ndk_context::android_context().context().cast()) };
            let loader = env
                .call_method(&ctx, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
                .l()?;
            let helper = env.new_string("io.github.pixeval.mobile.PixevalAlbum")?;
            let class = env
                .call_method(
                    loader,
                    "loadClass",
                    "(Ljava/lang/String;)Ljava/lang/Class;",
                    &[JValue::Object(&helper)],
                )?
                .l()?;
            let name = env.new_string(&item.name)?;
            let mime = env.new_string(mime)?;
            env.call_static_method(
                JClass::from(class),
                "save",
                "(Landroid/content/Context;ILjava/lang/String;Ljava/lang/String;)V",
                &[
                    JValue::Object(&ctx),
                    JValue::Int(item.source.as_raw_fd()),
                    JValue::Object(&name),
                    JValue::Object(&mime),
                ],
            )?
            .v()
        })
        .map_err(|_| "写入相册失败，请检查剩余空间或另存到文件".to_owned())
    })
    .await
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
async fn save_document(_: u64, export: Export) -> Result<bool, String> {
    let Export {
        source: _file,
        name: _name,
    } = export;
    Err("此宿主未提供系统文件选择器".into())
}

#[cfg(target_os = "android")]
async fn save_document(owner: u64, mut export: Export) -> Result<bool, String> {
    use nsh::{
        activity,
        jni::objects::{JObject, JValue},
    };
    use std::io::Write;
    use std::os::fd::FromRawFd;
    let pending = nsh::with_env(|env| {
        let string = |s| JValue::Object(s);
        let action = env.new_string("android.intent.action.CREATE_DOCUMENT")?;
        let intent = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;)V",
            &[string(&action)],
        )?;
        let category = env.new_string("android.intent.category.OPENABLE")?;
        env.call_method(
            &intent,
            "addCategory",
            "(Ljava/lang/String;)Landroid/content/Intent;",
            &[string(&category)],
        )?;
        let mime = match export
            .name
            .rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "gif" => "image/gif",
            "epub" => "application/epub+zip",
            "zip" | "cbz" => "application/zip",
            "mp4" => "video/mp4",
            "yaml" | "yml" => "application/yaml",
            "txt" => "text/plain",
            "md" => "text/markdown",
            "html" => "text/html",
            _ => "application/octet-stream",
        };
        let mime = env.new_string(mime)?;
        env.call_method(
            &intent,
            "setType",
            "(Ljava/lang/String;)Landroid/content/Intent;",
            &[string(&mime)],
        )?;
        let title = env.new_string("android.intent.extra.TITLE")?;
        let name = env.new_string(&export.name)?;
        env.call_method(
            &intent,
            "putExtra",
            "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
            &[string(&title), string(&name)],
        )?;
        type Picker = std::pin::Pin<
            Box<
                dyn Future<Output = Result<activity::ActivityResult, activity::ActivityError>>
                    + Send,
            >,
        >;
        let launched: Picker = Box::pin(activity::start_for_result(env, &intent));
        Ok(launched)
    })
    .map_err(|_| "无法打开系统文件选择器")?;
    let answer = pending.await.map_err(|_| "系统文件选择器未返回")?;
    if answer.code == activity::RESULT_CANCELED {
        return Ok(false);
    }
    if answer.code != activity::RESULT_OK {
        return Err("系统未返回文件".into());
    }
    let intent = answer.data.ok_or("系统未返回文件位置")?;
    // Checking the profile after returning from the picker prevents a late
    // result from exporting data after sign-out or account switching.
    edit_profile(owner, move |_| {
        let fd = nsh::with_env(|env| {
            // NSH keeps this application context as a global reference for the process.
            let ctx = unsafe { JObject::from_raw(ndk_context::android_context().context().cast()) };
            let resolver = env
                .call_method(
                    &ctx,
                    "getContentResolver",
                    "()Landroid/content/ContentResolver;",
                    &[],
                )?
                .l()?;
            let uri = env
                .call_method(intent.as_obj(), "getData", "()Landroid/net/Uri;", &[])?
                .l()?;
            let mode = env.new_string("wt")?;
            let pfd = env
                .call_method(
                    &resolver,
                    "openFileDescriptor",
                    "(Landroid/net/Uri;Ljava/lang/String;)Landroid/os/ParcelFileDescriptor;",
                    &[JValue::Object(&uri), JValue::Object(&mode)],
                )?
                .l()?;
            env.call_method(&pfd, "detachFd", "()I", &[])?.i()
        })
        .map_err(|_| "所选位置不可写，请重新选择")?;
        if fd < 0 {
            return Err("系统未能打开所选文件".into());
        }
        // detachFd transfers exclusive ownership of this descriptor to the caller.
        let mut dest = unsafe { File::from_raw_fd(fd) };
        std::io::copy(&mut export.source, &mut dest)
            .and_then(|_| dest.flush())
            .map_err(|_| "写入未完成，请检查所选位置的空间和权限")?;
        Ok(true)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn staging_cannot_cross_into_another_accounts_export() {
        let root = tempfile::tempdir().unwrap();
        let shares = root.path().join("shared-pages");
        let downloads = root.path().join("downloads");
        let hash = "a".repeat(64);
        let original = shares.join(&hash).join("第0001页.png");
        let other = shares
            .join("accounts/9001")
            .join(&hash)
            .join("第0001页.png");
        for file in [&original, &other] {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, b"fixture").unwrap();
        }
        assert_eq!(
            open_source(&original, &downloads, &shares).unwrap().name,
            "第0001页.png"
        );
        assert!(open_source(&other, &downloads, &shares).is_err());
        assert!(open_source(&other, &downloads, &shares.join("accounts/9001")).is_ok());
    }
}
