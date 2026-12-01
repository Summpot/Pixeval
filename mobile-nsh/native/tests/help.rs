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
    app.press("Exemples de filtres").unwrap();
    app.choose_menu_item("Syntaxe des filtres").unwrap();
    app.wait_for("Syntaxe des filtres").unwrap();
    app.press("Syntaxe des filtres").unwrap();
    app.choose_menu_item("Macros de chemin").unwrap();
    app.wait_for("Macros de chemin").unwrap();
    app.press("Français").unwrap();
    app.choose_menu_item("English").unwrap();
    app.wait_for("Download path macros").unwrap();
    app.press("Download path macros").unwrap();
    app.choose_menu_item("Subscriptions").unwrap();
    app.wait_for("Subscriptions").unwrap();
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
