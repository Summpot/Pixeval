mod common;

use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use std::fs;

#[test]
fn older_profile_settings_survive_request_option_edits_and_reopen() {
    let root = tempfile::tempdir().unwrap();
    let path = |name: &str| root.path().join(name);
    fs::create_dir(path("profile")).unwrap();
    fs::write(
        path("profile/mobile.json"),
        r#"{"language":"en-US","download_concurrency":7}"#,
    )
    .unwrap();
    let mut app = common::start(root.path());
    app.wait_for("API request settings").unwrap();
    app.set_environment("use headless popup menu", |env| {
        env.os = nsh_core::platform::Os::Windows
    }).unwrap();
    app.press("API request settings").unwrap();
    app.wait_for("Request interval · 700 ms").unwrap();
    app.wait_for("Target platform · Android").unwrap();
    app.press("Target platform · Android").unwrap();
    app.choose_menu_item("iOS").unwrap();
    app.type_text("id:image-mirror", "images.example").unwrap();
    app.press("Save settings").unwrap();
    app.wait_for("API request settings saved").unwrap();
    drop(app);

    let runtime = MobileRuntime::open(MobileDirectories {
        data: path("profile").display().to_string(),
        cache: path("cache").display().to_string(),
        downloads: path("downloads").display().to_string(),
    })
    .unwrap();
    let prefs = runtime.preferences();
    assert_eq!(prefs.target_filter, "for_ios");
    assert_eq!(prefs.mirror_host.as_deref(), Some("images.example"));
    assert!(runtime.edit_preferences(|p| p.mirror_host = Some("invalid.example/path".into())).is_err());
    assert_eq!(runtime.preferences().mirror_host.as_deref(), Some("images.example"));
    assert_eq!(prefs.download_concurrency, 7);
    assert_eq!(prefs.language, "en-US");
    assert!(runtime.edit_preferences(|p| p.cooldown_ms = 5001).is_err());
    assert_eq!(runtime.preferences().cooldown_ms, 700);
    runtime.edit_preferences(|p| p.cooldown_ms = 1500).unwrap();
    drop(runtime);

    let mut reopened = common::start(root.path());
    reopened.wait_for("API request settings").unwrap();
    reopened.press("API request settings").unwrap();
    reopened.wait_for("Request interval · 1500 ms").unwrap();
    reopened.wait_for("Target platform · iOS").unwrap();
}
