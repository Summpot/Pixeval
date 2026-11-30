use crate::accounts::{edit_profile, epoch, share_root};
use nsh_core::{
    file_dialog::FileFilter,
    picker::{FilePickRequest, PickedStatus},
    prelude::*,
};
use sha2::{Digest, Sha256};
use std::{io::Write, path::Path};

pub(super) const LIMIT: u64 = 128 * 1024;
pub(super) fn digest(yaml: &str) -> String {
    hex::encode(Sha256::digest(yaml.as_bytes()))
}
pub(super) fn read(
    path: &Path,
    default: impl FnOnce() -> Result<String, String>,
) -> Result<String, String> {
    match std::fs::read_to_string(path) {
        Ok(s) if s.len() as u64 <= LIMIT => Ok(s),
        Ok(_) => Err("布局文件超过 128 KiB".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => default(),
        Err(_) => Err("无法读取本资料的布局文件".into()),
    }
}
pub(super) fn write(path: &Path, yaml: &str) -> Result<(), String> {
    if yaml.len() as u64 > LIMIT {
        return Err("布局文件超过 128 KiB".into());
    }
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().ok_or("无效的设置目录")?)
        .map_err(|_| "无法写入布局设置")?;
    temp.write_all(yaml.as_bytes())
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|_| "无法写入布局设置")?;
    temp.persist(path).map_err(|_| "无法保存布局")?;
    Ok(())
}
pub(super) async fn pick() -> Result<Option<String>, String> {
    let owner = epoch();
    let request = FilePickRequest::default()
        .max_size(LIMIT)
        .filter(FileFilter::new("YAML", ["yaml", "yml"]));
    let Some(file) = pick_files(request).await.into_iter().next() else {
        return Ok(None);
    };
    if owner != epoch() {
        return Err("资料已切换".into());
    }
    if file.status != PickedStatus::Read {
        return Err("无法读取所选文件或超过 128 KiB".into());
    }
    std::str::from_utf8(file.data.bytes())
        .map(|s| Some(s.to_owned()))
        .map_err(|_| "布局文件须为 UTF-8".into())
}
pub(super) async fn export(
    name: &'static str,
    default: fn() -> Result<String, String>,
) -> Result<String, String> {
    let root = share_root()?;
    edit_profile(epoch(), move |rt| {
        let yaml = read(&Path::new(&rt.directories().data).join(name), default)?;
        crate::shared_page::publish(&root, &digest(&yaml), name, yaml.as_bytes())
    })
    .await
}
