mod common;
use nsh_core::{ImageData, picker::PickedFile};
use serde_json::{Value, json};
use std::{fs, time::Duration};

#[test]
fn preview_import_export_cancel_and_reset_portable_fields_in_one_profile() {
    let root = tempfile::tempdir().unwrap();
    let profile = root.path().join("profile");
    fs::create_dir(&profile).unwrap();
    let saved = profile.join("mobile.json");
    fs::write(
        &saved,
        json!({"language":"fr-FR","download_concurrency":7,"mcp_port":18111}).to_string(),
    )
    .unwrap();
    let prefs = || serde_json::from_slice::<Value>(&fs::read(&saved).unwrap()).unwrap();
    let mut app = common::start(root.path());
    app.call_fake(
        "nsh-extra/share",
        "answer",
        &[json!({"action":"dismissed"})],
    )
    .unwrap();
    app.wait_for_within("Plus", Duration::from_secs(30))
        .unwrap();
    app.press("Plus").unwrap();
    app.wait_for("Aller à la rubrique « Paramètres »").unwrap();
    app.press("Aller à la rubrique « Paramètres »").unwrap();
    app.press("Transférer les paramètres").unwrap();
    let file = |yaml: &'static str| {
        vec![PickedFile::new(
            "settings.yaml",
            "application/yaml",
            ImageData::new(yaml.as_bytes().to_vec()),
        )]
    };
    app.on_pick(move |_|file("ApplicationSettings:\n  CultureName: ru-RU\nNetworkSettings:\n  ApiRequestCooldown: 1200\nSearchSettings:\n  SauceNaoApiKey: fake-sensitive-value\n  DefaultSimpleWorkType: Novel\nDownloadSettings:\n  DownloadFormats:\n    IllustrationDownloadFormat: Cbz\n"));
    app.press("Importer settings.yaml").unwrap();
    app.wait_for("Intervalle des requêtes API · 1200").unwrap();
    app.wait_for("Ignoré · SearchSettings.SauceNaoApiKey")
        .unwrap();
    assert!(!app.screen().texts().iter().any(|text| text.contains("fake-sensitive-value")));
    assert_eq!(prefs()["language"], "fr-FR");
    app.press("Appliquer ces paramètres").unwrap();
    app.wait_for("Настройки сохранены").unwrap();
    let updated = prefs();
    assert_eq!(updated["language"], "ru-RU");
    assert_eq!(updated["search_default_type"], "novel");
    assert_eq!(updated["illustration_format"], "Cbz");
    assert_eq!(updated["download_concurrency"], 7);
    assert_eq!(updated["mcp_port"], 18111);
    app.press("Экспортировать текущие настройки").unwrap();
    app.wait_for_within("Экспортировать текущие настройки", Duration::from_secs(30))
        .unwrap();
    let shares = app.call_fake("nsh-extra/share", "shares", &[]).unwrap();
    let exported = fs::read_to_string(shares[0]["files"][0].as_str().unwrap()).unwrap();
    let roundtrip:Value=serde_json::from_str(&pixeval_config::yaml_to_json(exported.clone()).unwrap()).unwrap();
    assert_eq!(roundtrip["NetworkSettings"]["ApiRequestCooldown"],1200,"{exported}");
    assert!(
        !exported.contains("fake-sensitive-value")
            && !exported.contains("SauceNaoApiKey")
            && !exported.contains("18111")
    );
    app.on_pick(move |_| file("NetworkSettings:\n  ApiRequestCooldown: 5001\n"));
    app.press("Импортировать settings.yaml").unwrap();
    app.wait_for("id:transfer-error").unwrap();
    assert_eq!(prefs(), updated);
    app.on_pick(move |_| file("NativeShell:\n  WorkFilterExpression: '(('"));
    app.press("Импортировать settings.yaml").unwrap();
    app.wait_for("id:transfer-error").unwrap();
    assert_eq!(prefs(), updated);
    app.press("Посмотреть настройки по умолчанию").unwrap();
    app.wait_for("Интервал запросов API · 700").unwrap();
    app.press("Отменить изменения").unwrap();
    assert_eq!(prefs(), updated);
    app.press("Посмотреть настройки по умолчанию").unwrap();
    app.wait_for("Применить эти настройки").unwrap();
    app.press("Применить эти настройки").unwrap();
    app.wait_for("设置已保存").unwrap();
    assert_eq!(prefs()["cooldown_ms"], 700);
    assert_eq!(prefs()["mcp_port"], 18111);
    drop(app);
    let mut reopened = common::start(root.path());
    common::open_settings(&mut reopened);
    reopened.press("API 请求设置").unwrap();
    reopened.wait_for("请求冷却 · 700 毫秒").unwrap();
}
