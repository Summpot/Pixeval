use crate::runtime;
use nsh_core::prelude::*;
use pixeval_cache::CacheStats;

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct ImageCacheUsage {
    pub memory_entries: u32,
    pub disk_capacity_bytes: f64,
}

impl From<CacheStats> for ImageCacheUsage {
    fn from(stats: CacheStats) -> Self {
        Self {
            memory_entries: stats.entry_count,
            disk_capacity_bytes: stats.total_allocated_bytes as f64,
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
        Ok(runtime().await?.cache().stats().into())
    }

    /// Clears image entries from memory and disk, then reads the current usage.
    pub async fn clear() -> Result<ImageCacheUsage, String> {
        let cache = runtime().await?.cache();
        blocking(move || {
            cache.clear().map_err(|e| e.to_string())?;
            Ok(cache.stats().into())
        })
        .await
        .map_err(|e| e.to_string())?
    }
}
