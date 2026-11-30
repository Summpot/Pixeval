use crate::{
    accounts::{edit_profile, epoch},
    runtime,
};
use nsh_core::prelude::*;
use pixeval_native::app::mobile::MobileRuntime;

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct ImageCacheUsage {
    pub profile: String,
    pub memory_entries: u32,
    pub memory_bytes: f64,
    pub disk_capacity_bytes: f64,
    pub requested_mib: u32,
}

impl ImageCacheUsage {
    fn read(runtime: &MobileRuntime, owner: u64) -> Self {
        let stats = runtime.cache().stats();
        Self {
            profile: owner.to_string(),
            memory_entries: stats.entry_count,
            memory_bytes: stats.total_used_bytes as f64,
            disk_capacity_bytes: stats.total_allocated_bytes as f64,
            requested_mib: runtime.preferences().image_cache_limit_mib,
        }
    }
}

/// Image data in the current runtime. Downloads and profile storage are separate.
#[module]
pub struct ReaderImageCache;

#[module]
impl ReaderImageCache {
    /// Returns the in-memory entry count and configured disk capacity.
    pub async fn usage() -> Result<ImageCacheUsage, String> {
        let owner = epoch();
        runtime().await?;
        edit_profile(owner, move |rt| Ok(ImageCacheUsage::read(rt, owner))).await
    }

    /// Applies the disk limit when this profile next opens its cache.
    pub async fn set_limit(profile: String, mib: u32) -> Result<ImageCacheUsage, String> {
        let owner = profile.parse().map_err(|_| "资料无效")?;
        edit_profile(owner, move |rt| {
            rt.edit_preferences(|p| p.image_cache_limit_mib = mib)?;
            Ok(ImageCacheUsage::read(rt, owner))
        })
        .await
    }

    /// Clears image entries from memory and disk, then reads the current usage.
    pub async fn clear(profile: String) -> Result<ImageCacheUsage, String> {
        let owner = profile.parse().map_err(|_| "资料无效")?;
        edit_profile(owner, move |rt| {
            rt.cache().clear().map_err(|e| e.to_string())?;
            Ok(ImageCacheUsage::read(rt, owner))
        })
        .await
    }

    /// Removes history only from the profile that opened the confirmation dialog.
    pub async fn clear_history(profile: String, kind: String) -> Result<(), String> {
        let owner = profile.parse().map_err(|_| "资料无效")?;
        edit_profile(owner, move |rt| {
            let history = rt.storage().history();
            match kind.as_str() {
                "browse" => history.clear_browse_history(),
                "search" => history.clear_search_history(),
                "downloads" => return rt.downloads().clear_work_history(),
                _ => return Err("未知历史类型".into()),
            }
            .map_err(|error| error.to_string())
        })
        .await
    }
}
