use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::Path;

pub fn start(profile: &Path) -> Headless {
    start_entry(profile, "../App.tsx")
}

pub fn start_entry(profile: &Path, path: &str) -> Headless {
    start_entry_on(profile, path, None)
}

pub fn start_entry_on(profile: &Path, path: &str, os: Option<nsh_core::platform::Os>) -> Headless {
    let sets = vec![
        nsh_base::registry(),
        nsh_extra::registry(),
        pixeval_nsh::registry(),
    ];
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    let manifest: serde_json::Value =
        serde_json::from_str(include_str!("../../../nsh.json")).unwrap();
    let bundle = nsh_testing::compile_tsx(entry, &sets)
        .unwrap()
        .with_capabilities_json(Some(&manifest["capabilities"].to_string()))
        .unwrap();
    let mut config = EngineConfig::new(bundle);
    config.ui_sets = sets;
    config.data_dir = Some(profile.to_owned());
    if let Some(os) = os {
        config.environment.os = os;
    }
    config.environment.locale = nsh_core::platform::Locale::parse("zh-Hans").unwrap();
    config.environment.locale_settings.languages = nsh_core::platform::Languages::parse(["zh-Hans"]).unwrap();
    Headless::start(config).unwrap()
}

// A test executable models one mobile process and can own only one profile at a time.
#[allow(dead_code)]
pub fn exclusive_runtime() -> std::sync::MutexGuard<'static, ()> {
    static RUNTIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    RUNTIME.lock().unwrap_or_else(|e| e.into_inner())
}

#[allow(dead_code)]
pub fn open_downloads(app: &mut Headless) {
    app.wait_for_within("id:nav-tab-Download", std::time::Duration::from_secs(30)).unwrap();
    app.press("id:nav-tab-Download").unwrap();
    app.wait_for("id:download-center").unwrap();
}

#[allow(dead_code)]
pub fn open_settings(app: &mut Headless) {
    app.wait_for_within("id:nav-tab-More", std::time::Duration::from_secs(30)).unwrap();
    app.press("id:nav-tab-More").unwrap();
    app.wait_for("id:more-Settings").unwrap();
    app.press("id:more-Settings").unwrap();
    app.wait_for("id:settings-center").unwrap();
}
