use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::Path;

pub fn start(profile: &Path) -> Headless {
    let sets = vec![nsh_base::registry(), pixeval_nsh::registry()];
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("../App.tsx");
    let bundle = nsh_testing::compile_tsx(entry, &sets).unwrap();
    let mut config = EngineConfig::new(bundle);
    config.ui_sets = sets;
    config.data_dir = Some(profile.to_owned());
    Headless::start(config).unwrap()
}
