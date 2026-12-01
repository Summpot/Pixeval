use nsh_core::host_channel::ModuleFake;
use nsh_core::platform::{Languages, Locale, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use serde_json::json;
use std::{path::Path, sync::mpsc, time::Duration};

#[test]
fn detail_sheet_submits_confirmed_pages_and_allows_retry() {
    let profile = tempfile::tempdir().unwrap();
    let sets = vec![
        nsh_base::registry(),
        nsh_extra::registry(),
        pixeval_nsh::registry(),
    ];
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("../App.tsx");
    let mut config = EngineConfig::new(nsh_testing::compile_tsx(entry, &sets).unwrap());
    config.ui_sets = sets;
    config.data_dir = Some(profile.path().to_owned());
    config.environment.os = Os::Android;
    config.environment.locale = Locale::parse("zh-Hans").unwrap();
    config.environment.locale_settings.languages = Languages::parse(["zh-Hans"]).unwrap();

    let module = "pixeval/reader";
    for (name, value) in [
        (
            "MobileAccounts.list",
            json!({"activeUid":"42","accounts":[{"uid":"42","name":"Reader"}]}),
        ),
        (
            "HomeCards.list",
            json!({"layout":{"cards":[]},"sources":[]}),
        ),
        (
            "PixivLinks.detail",
            json!({"title":"Five pages","summary":"","links":[],"tags":[],
            "stats":[],"tagTranslations":[],"downloadPages":5,"bookmarked":false}),
        ),
        ("WorkActivity.isSaved", json!(false)),
    ] {
        config
            .host
            .fake_module_export(module, name, ModuleFake::Value(value));
    }
    let enqueue = "WorkActivity.downloadPages";
    let (requests, calls) = mpsc::channel();
    config
        .host
        .fake_module_export(module, enqueue, ModuleFake::Call(enqueue.into()));
    config
        .host
        .handle_module_fake(enqueue, move |call| requests.send(call).unwrap());
    let expect = |pages: &[u32]| {
        let call = calls.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(
            call.data(),
            &json!(["42", {"kind":"artwork","id":"9007199254740993"}, pages])
        );
        call
    };
    let mut app = Headless::start_with_link(config, "pixeval://illust/9007199254740993").unwrap();
    let trigger = "id:detail-pick-pages";
    let input = "id:download-page-numbers";
    app.wait_for(trigger).unwrap();
    app.press(trigger).unwrap();
    app.type_text(input, "4,2-3,3").unwrap();
    app.press("检查页码").unwrap();
    app.wait_for("将下载所选 3 页").unwrap();
    app.back().unwrap();
    app.wait_for_gone("确认下载所选页", Duration::from_secs(3))
        .unwrap();
    assert!(calls.try_recv().is_err());

    app.press(trigger).unwrap();
    app.clear(input).unwrap();
    app.type_text(input, "6").unwrap();
    app.press("检查页码").unwrap();
    app.wait_for("页码应在 1 至 5 之间，范围从小到大").unwrap();
    assert!(calls.try_recv().is_err());
    app.clear(input).unwrap();
    app.type_text(input, "4,2-3,3").unwrap();
    app.press("检查页码").unwrap();
    app.press("确认下载所选页").unwrap();
    expect(&[2, 3, 4]).reject("fixture queue unavailable");
    app.wait_for("text:/fixture queue unavailable/").unwrap();
    app.press("确认下载所选页").unwrap();
    expect(&[2, 3, 4]).resolve(json!({"added":1,"failed":[4],"error":"fixture page failure"}));
    app.wait_for("新建 1 页，已在队列 1 页").unwrap();
    app.wait_for("待重试 1 页 · fixture page failure").unwrap();
    app.press("检查页码").unwrap();
    app.wait_for("将下载所选 1 页").unwrap();
    app.press("确认下载所选页").unwrap();
    expect(&[4]).resolve(json!({"added":1,"failed":[],"error":""}));
    app.wait_for("新建 1 页，已在队列 0 页").unwrap();
    app.back().unwrap();
    app.wait_for_gone("新建 1 页，已在队列 0 页", Duration::from_secs(3))
        .unwrap();
    app.wait_for("ID · 9007199254740993").unwrap();
    assert!(calls.try_recv().is_err());
}
