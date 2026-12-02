mod common;

#[test]
fn offline_help_keeps_the_selected_topic_and_saved_language() {
    let root = tempfile::tempdir().unwrap();
    let profile = root.path().join("profile");
    std::fs::create_dir(&profile).unwrap();
    std::fs::write(profile.join("mobile.json"), r#"{"language":"fr-FR"}"#).unwrap();
    let open = |navigation_label: &str, help: &str| {
        let mut app = common::start(root.path());
        app.set_environment("native popup menus", |env| {
            env.os = nsh_core::platform::Os::Windows
        })
        .unwrap();
        app.wait_for(navigation_label).unwrap();
        common::open_settings(&mut app);
        app.wait_for(help).unwrap();
        app.press(help).unwrap();
        app
    };
    let mut app = open("Aller à la rubrique « Recherche »", "Aide");
    app.wait_for("Exemples de filtres").unwrap();
    app.press("Syntaxe des filtres").unwrap();
    app.wait_for("Expression").unwrap();
    assert!(app.screen().accessibility_state("id:help-topic-filters").unwrap().selected);
    app.press("Macros de chemin").unwrap();
    app.press("Français").unwrap();
    app.choose_menu_item("English").unwrap();
    app.wait_for("Download path macros").unwrap();
    assert!(app.screen().accessibility_state("id:help-topic-macros").unwrap().selected);
    app.press("Subscriptions").unwrap();
    app.wait_for("Add a source").unwrap();
    drop(app);
    let mut app = open("Navigate to Search", "Help");
    app.wait_for("Filter examples").unwrap();
    app.press("English").unwrap();
    app.choose_menu_item("Русский").unwrap();
    app.wait_for("Примеры фильтров").unwrap();
    app.press("Русский").unwrap();
    app.choose_menu_item("简体中文").unwrap();
    app.wait_for("筛选示例").unwrap();
    app.back().unwrap();
    app.wait_for("id:settings-center").unwrap();
    app.back().unwrap();
    app.wait_for("导航 · 搜索").unwrap();
    app.press("更多").unwrap();
    app.wait_for("导航 · 设置").unwrap();
}

#[test]
fn bundled_markdown_uses_the_features_enabled_for_the_mobile_help_reader() {
    use nsh_base::text_view::Parser;
    use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
    use serde::Deserialize;
    use serde_json::Value;
    use std::collections::BTreeMap;

    #[derive(Deserialize)]
    struct HelpContent {
        topics: Vec<String>,
        subscriptions: BTreeMap<String, String>,
    }

    // NSH serializes both its Block::Math and Inline::Math as a tagged math node.
    fn contains_formula(node: &Value) -> bool {
        match node {
            Value::Object(fields) => {
                fields.get("type").and_then(Value::as_str) == Some("math")
                    || fields.values().any(contains_formula)
            }
            Value::Array(items) => items.iter().any(contains_formula),
            _ => false,
        }
    }

    let parses_formula = |markdown: &str| {
        contains_formula(&serde_json::to_value(Parser::new().markdown(markdown)).unwrap())
    };
    assert!(parses_formula("Inline $x^2$"));
    assert!(parses_formula("$$\nx^2\n$$"));
    assert!(!parses_formula("Literal `$x$`"));

    let content: HelpContent =
        serde_json::from_str(include_str!("../../assets/help-content.json")).unwrap();
    let manifest: Value = serde_json::from_str(include_str!("../../nsh.json")).unwrap();
    let math_enabled = manifest["features"]
        .as_array()
        .is_some_and(|features| features.iter().any(|value| value.as_str() == Some("math")));
    let root = tempfile::tempdir().unwrap();
    let path = |name: &str| root.path().join(name).display().to_string();
    let runtime = MobileRuntime::open(MobileDirectories {
        data: path("profile"),
        cache: path("cache"),
        downloads: path("downloads"),
    }).unwrap();
    assert!(!content.topics.is_empty());
    for language in ["zh-Hans", "en-US", "ru-RU", "fr-FR"] {
        assert!(content.subscriptions.contains_key(language), "missing {language} help");
    }
    for (language, subscriptions) in &content.subscriptions {
        for topic in &content.topics {
            let markdown = if topic == "subscriptions" {
                subscriptions.as_str()
            } else {
                runtime.localized_help(language, topic)
            };
            assert!(!markdown.trim().is_empty(), "missing help for {language}/{topic}");
            assert!(
                !parses_formula(markdown) || math_enabled,
                "Help {language}/{topic} contains a formula. Enable the native math feature in nsh.json."
            );
        }
    }
}
