use pixeval_booru::{BooruClient, BooruPlatform};
use pixeval_maho::system_proxy::{SYSTEM_PROXY, register_system_proxy};
use pixeval_native::app::mobile::MobilePreferences;
use pixeval_saucenao::SauceNaoClient;
use std::{io, sync::Mutex};

static ORIGINS: Mutex<Vec<String>> = Mutex::new(Vec::new());

#[tokio::test]
async fn image_search_and_source_lookup_follow_the_same_profile_proxy() {
    register_system_proxy(|origin| {
        ORIGINS.lock().unwrap().push(origin.to_string());
        Err(io::Error::new(
            io::ErrorKind::NotConnected,
            "offline fixture",
        ))
    });
    let mut profile = MobilePreferences::default();
    assert_eq!(profile.request_proxy().as_deref(), Some(SYSTEM_PROXY));
    let search = SauceNaoClient::new("offline-fixture".into(), profile.request_proxy());
    assert!(search.search_once(vec![1, 2, 3]).await.is_err());
    let booru = BooruClient::new(profile.request_proxy());
    assert!(
        booru
            .get_post(BooruPlatform::Danbooru, "42".into())
            .await
            .is_err()
    );
    let origins = ORIGINS.lock().unwrap();
    assert_eq!(origins.len(), 2);
    assert!(origins[0].starts_with("https://saucenao.com"));
    assert!(origins[1].starts_with("https://danbooru.donmai.us"));
    profile.proxy_url = Some(String::new());
    assert_eq!(profile.request_proxy().as_deref(), Some(""));
    profile.proxy_url = Some("http://127.0.0.1:8080".into());
    assert_eq!(profile.request_proxy(), profile.proxy_url);
}
