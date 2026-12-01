// Only injected into the dedicated offline Android application by offline_candidate.py.
use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

const DIR: &str = "/data/user/0/io.github.pixeval.tests.offline/files";

pub(super) fn record(gate: &Option<u64>, event: &str) {
    if let Some(id) = gate {
        let line = format!("{id}\t{event}\n");
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(Path::new(DIR).join("decode-events.tsv"))
            .and_then(|mut file| file.write_all(line.as_bytes()))
            .expect("record offline decode probe");
    }
}

pub(super) fn wait_after_decode() -> Option<u64> {
    let root = Path::new(DIR);
    let arm = root.join("arm-decode");
    let id = fs::read_to_string(&arm).ok()?.trim().parse::<u64>().ok()?;
    fs::rename(arm, root.join(format!("claimed-decode-{id}"))).ok()?;
    let gate = Some(id);
    record(&gate, "decoded");
    let deadline = Instant::now() + Duration::from_secs(240);
    let release = root.join(format!("release-decode-{id}"));
    while !release.is_file() {
        if Instant::now() >= deadline {
            record(&gate, "timeout");
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    record(&gate, "released");
    gate
}
