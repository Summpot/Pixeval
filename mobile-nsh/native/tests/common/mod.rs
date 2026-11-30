use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::Path;

pub fn start(profile: &Path) -> Headless {
    start_entry(profile, "../App.tsx")
}

pub fn start_entry(profile: &Path, path: &str) -> Headless {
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
    let mut app = Headless::start(config).unwrap();
    app.set_environment("test interface language", |env| {
        env.locale = nsh_core::platform::Locale::parse("zh-Hans").unwrap();
        env.locale_settings.languages = nsh_core::platform::Languages::parse(["zh-Hans"]).unwrap();
    }).unwrap();
    app
}

// A test executable models one mobile process and can own only one profile at a time.
#[allow(dead_code)]
pub fn exclusive_runtime() -> std::sync::MutexGuard<'static, ()> {
    static RUNTIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    RUNTIME.lock().unwrap_or_else(|e| e.into_inner())
}
