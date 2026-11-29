use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::Path;

pub fn start(profile: &Path) -> Headless {
    let sets = vec![
        nsh_base::registry(),
        nsh_extra::registry(),
        pixeval_nsh::registry(),
    ];
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("../App.tsx");
    let manifest: serde_json::Value =
        serde_json::from_str(include_str!("../../../nsh.json")).unwrap();
    let bundle = nsh_testing::compile_tsx(entry, &sets)
        .unwrap()
        .with_capabilities_json(Some(&manifest["capabilities"].to_string()))
        .unwrap();
    let mut config = EngineConfig::new(bundle);
    config.ui_sets = sets;
    config.data_dir = Some(profile.to_owned());
    Headless::start(config).unwrap()
}
