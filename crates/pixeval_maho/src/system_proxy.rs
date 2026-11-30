use std::{io, sync::OnceLock};

/// Internal transport selection. Persist the user's mode separately from this marker.
pub const SYSTEM_PROXY: &str = "system://platform";
type Resolver = fn(&str) -> io::Result<Option<String>>;
static RESOLVER: OnceLock<Resolver> = OnceLock::new();

/// The host installs its platform selector once. Each new connection supplies its origin.
pub fn register_system_proxy(resolve: Resolver) {
    let _ = RESOLVER.set(resolve);
}

pub fn has_system_proxy_selector() -> bool {
    RESOLVER.get().is_some()
}

pub(crate) async fn resolve(url: String) -> io::Result<Option<String>> {
    let callback = *RESOLVER
        .get()
        .ok_or_else(|| io::Error::new(io::ErrorKind::Unsupported, "System proxy unavailable"))?;
    tokio::task::spawn_blocking(move || callback(&url))
        .await
        .map_err(io::Error::other)?
}
