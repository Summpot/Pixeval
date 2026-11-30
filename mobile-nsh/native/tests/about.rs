mod common;
use serde_json::{Value, json};
use std::{fs, time::Duration};

#[test]
fn about_lists_offline_credits_and_exports_aggregate_diagnostics() {
    let root = tempfile::tempdir().unwrap();
    let private = root.path().join("profile");
    fs::create_dir(&private).unwrap();
    fs::write(
        private.join("mobile.json"),
        r#"{"pinned_tags":["private-tag-fixture"]}"#,
    )
    .unwrap();
    let mut app = common::start(root.path());
    app.call_fake(
        "nsh-extra/share",
        "answer",
        &[json!({"action":"dismissed"})],
    )
    .unwrap();
    app.wait_for_within("更多", Duration::from_secs(30))
        .unwrap();
    app.press("更多").unwrap();
    app.wait_for("导航 · 设置").unwrap();
    app.press("导航 · 设置").unwrap();
    app.press("关于与反馈").unwrap();
    app.press("赞助者").unwrap();
    app.wait_for("探姬 · @PerolNotsfsssf").unwrap();
    app.press("开源依赖").unwrap();
    app.wait_for("nsh-core 0.7.2 · Apache-2.0").unwrap();
    app.press("版本说明").unwrap();
    app.wait_for("查看项目发布记录").unwrap();
    app.press("查看诊断日志").unwrap();
    app.wait_for("导出诊断日志").unwrap();
    app.press("导出诊断日志").unwrap();
    app.wait_for_within("导出诊断日志", Duration::from_secs(30))
        .unwrap();
    let shares = app.call_fake("nsh-extra/share", "shares", &[]).unwrap();
    let path = std::path::Path::new(shares[0]["files"][0].as_str().unwrap());
    assert_eq!(path.file_name().unwrap(), "pixeval-diagnostics.json");
    let content = fs::read_to_string(path).unwrap();
    let parsed: Value = serde_json::from_str(&content).unwrap();
    assert_eq!(parsed["schema"], 1);
    assert!(
        parsed["process_events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e[1] == "runtime-open")
    );
    assert!(parsed["ordinary_downloads_by_state"].is_object());
    assert!(
        !content.contains("private-tag-fixture")
            && !content.contains(root.path().to_str().unwrap())
    );
}
