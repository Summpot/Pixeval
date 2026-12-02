mod common;

use pixeval_mako::{Illustration, Novel, User, WorkEntry};
use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use pixeval_native::app::mobile_activity::{page, saved, set_saved};

#[test]
fn blocking_from_a_detail_targets_the_exact_author_or_tag_and_invalidates_the_open_list() {
    let profile = tempfile::tempdir().unwrap();
    let mut app = common::start_entry_on(
        profile.path(),
        "../tests/fixtures/Relations.tsx",
        Some(nsh_core::platform::Os::Windows),
    );
    app.wait_for("Detail filter fixture").unwrap();
    app.press("Detail filter fixture").unwrap();
    app.press("屏蔽作者或标签").unwrap();
    app.choose_menu_item("屏蔽此作者").unwrap();
    app.wait_for("Block author:9007199254740993 · Reads 1")
        .unwrap();
    app.press("屏蔽作者或标签").unwrap();
    app.choose_menu_item("#海边").unwrap();
    app.wait_for("已屏蔽标签 · 海边").unwrap();
    app.wait_for("Block tag:海边 · Reads 2").unwrap();
}

#[test]
fn history_and_watch_later_preserve_types_order_and_profile_across_restarts() {
    let root = tempfile::tempdir().unwrap();
    let open = || {
        MobileRuntime::open(MobileDirectories {
            data: root.path().join("profile").display().to_string(),
            cache: root.path().join("cache").display().to_string(),
            downloads: root.path().join("downloads").display().to_string(),
        })
        .unwrap()
    };
    let session = open();
    let author = User {
        id: 4,
        name: "Local author".into(),
        account: "fixture".into(),
        ..Default::default()
    };
    for id in 1..=42 {
        let work = WorkEntry::Illust {
            illustration: Illustration {
                id,
                title: format!("Artwork {id}"),
                user: author.clone(),
                create_date: "2024-01-01T00:00:00Z".into(),
                ..Default::default()
            },
        };
        session.record_browse(work).unwrap();
    }
    let work = WorkEntry::NovelWork {
        novel: Novel {
            id: 42,
            title: "Novel 42".into(),
            user: author,
            create_date: "2024-01-01T00:00:00Z".into(),
            ..Default::default()
        },
    };
    session.record_browse(work).unwrap();
    set_saved(&session, true, 42, true).unwrap();
    set_saved(&session, true, 42, true).unwrap();
    assert!(!saved(&session, false, 42).unwrap());
    let (first, cursor) = page(&session, false, None).unwrap();
    assert_eq!(first.len(), 40);
    let (more, end) = page(&session, false, cursor).unwrap();
    assert_eq!(more.len(), 3);
    assert!(end.is_none());
    drop(session);
    let mut app = common::start(root.path());
    // Headless models the Android split columns. The default iOS backend
    // requires UIKit to hide the inactive column in compact windows.
    app.set_environment("Android phone navigation", |env| {
        env.os = nsh_core::platform::Os::Android;
        env.idiom = nsh_core::platform::Idiom::Phone;
    })
    .unwrap();
    app.wait_for("id:nav-tab-More").unwrap();
    app.press("id:nav-tab-More").unwrap();
    app.press("id:more-WatchLater").unwrap();
    app.wait_for("Novel 42").unwrap();
    app.press("Novel 42").unwrap();
    app.wait_for("ID · 42").unwrap();
    app.press("id:detail-more").unwrap();
    app.wait_for("复制 ID").unwrap();
    app.back().unwrap();
    app.wait_for_gone("id:detail-copy-id", std::time::Duration::from_secs(5))
        .unwrap();
    app.wait_for("ID · 42").unwrap();
    app.back().unwrap();
    app.wait_for("Novel 42").unwrap();
    app.back().unwrap();
    app.press("id:more-BrowsingHistory").unwrap();
    app.wait_for("Novel 42").unwrap();
    app.wait_for("Artwork 42").unwrap();
    drop(app);
    let session = open();
    set_saved(&session, true, 42, false).unwrap();
    assert!(!saved(&session, true, 42).unwrap());
    assert_eq!(page(&session, true, None).unwrap().0.len(), 0);
    assert_eq!(page(&session, false, None).unwrap().0.len(), 40);
}

#[test]
fn bookmark_visibility_and_list_reconcile_once_even_when_an_acknowledgement_is_lost_after_back() {
    let profile = tempfile::tempdir().unwrap();
    let mut app = common::start_entry_on(
        profile.path(),
        "../tests/fixtures/Relations.tsx",
        Some(nsh_core::platform::Os::Android),
    );
    app.wait_for("打开详情").unwrap();
    app.press("打开详情").unwrap();
    app.press("管理收藏").unwrap();
    app.wait_for("尚未收藏").unwrap();
    app.press("私密").unwrap();
    app.type_text("收藏标签", "暂存").unwrap();
    app.back().unwrap();
    app.wait_for("列表：未收藏；写入 0；刷新 0").unwrap();
    app.press("管理收藏").unwrap();
    app.wait_for("尚未收藏").unwrap();
    app.press("私密").unwrap();
    app.type_text("收藏标签", "海").unwrap();
    app.press("添加收藏标签").unwrap();
    app.wait_for("移除标签 海").unwrap();
    app.press("保存收藏").unwrap();
    app.wait_for("列表：私密 · 海；写入 1；刷新 1").unwrap();
    app.press("拒绝更改").unwrap();
    app.press("管理收藏").unwrap();
    app.wait_for("已私密收藏").unwrap();
    app.press("取消收藏").unwrap();
    app.back().unwrap();
    app.press("结束请求").unwrap();
    app.wait_for("列表：私密 · 海；写入 2；刷新 2").unwrap();
    app.press("管理收藏").unwrap();
    app.wait_for("已私密收藏").unwrap();
    app.back().unwrap();
    app.press("丢失回执").unwrap();
    app.press("管理收藏").unwrap();
    app.press("取消收藏").unwrap();
    app.back().unwrap();
    app.press("返回列表").unwrap();
    app.press("结束请求").unwrap();
    app.wait_for("列表：未收藏；写入 3；刷新 3").unwrap();
    app.press("打开详情").unwrap();
    app.press("管理收藏").unwrap();
    app.wait_for("尚未收藏").unwrap();
}

#[test]
fn relation_and_batch_controls_use_the_current_language_without_changing_targets() {
    let profile = tempfile::tempdir().unwrap();
    let mut app = common::start_entry_on(
        profile.path(),
        "../tests/fixtures/Relations.tsx",
        Some(nsh_core::platform::Os::Windows),
    );
    for (lang, bookmark, follow, inactive, all, review, prompt, back, exit) in [
        (
            "en",
            "Manage bookmark",
            "Manage follow",
            "Not following",
            "Select all loaded works",
            "Review selected action",
            "Apply “Bookmark publicly” to 2 works?",
            "Back to selection",
            "Exit selection",
        ),
        (
            "fr",
            "Gérer le favori",
            "Gérer le suivi",
            "Aucun suivi",
            "Sélectionner toutes les œuvres chargées",
            "Vérifier l’action sélectionnée",
            "Appliquer « Ajouter aux favoris publics » à 2 œuvres ?",
            "Revenir à la sélection",
            "Quitter la sélection",
        ),
        (
            "ru",
            "Управление закладкой",
            "Управление подпиской",
            "Подписки нет",
            "Выбрать все загруженные работы",
            "Проверить выбранное действие",
            "Применить «Добавить в публичные закладки» к работам (2)?",
            "Вернуться к выбору",
            "Выйти из режима выбора",
        ),
        (
            "zh",
            "管理收藏",
            "管理关注",
            "尚未关注",
            "全选已载入",
            "检查所选操作",
            "对 2 件作品执行「公开收藏」？",
            "返回选择",
            "取消多选",
        ),
    ] {
        app.wait_for("Fixture language").unwrap();
        app.press("Fixture language").unwrap();
        app.choose_menu_item(lang).unwrap();
        app.press("打开详情").unwrap();
        app.wait_for(bookmark).unwrap();
        app.press("返回列表").unwrap();
        app.press("Author fixture").unwrap();
        app.press(follow).unwrap();
        app.wait_for(inactive).unwrap();
        app.back().unwrap();
        app.press("返回列表").unwrap();
        app.press("Batch fixture").unwrap();
        app.press(all).unwrap();
        app.press(review).unwrap();
        app.wait_for(prompt).unwrap();
        app.press(back).unwrap();
        app.press(exit).unwrap();
    }
}

#[test]
fn closing_an_unconfirmed_submission_refreshes_the_list_and_keeps_the_draft_locked() {
    let profile = tempfile::tempdir().unwrap();
    let mut app = common::start_entry_on(
        profile.path(),
        "../tests/fixtures/CommentEditor.tsx",
        Some(nsh_core::platform::Os::Windows),
    );
    app.wait_for("Open editor fixture").unwrap();
    app.press("Open editor fixture").unwrap();
    app.wait_for("评论草稿").unwrap();
    app.type_text("评论草稿", "海").unwrap();
    app.press("发送评论").unwrap();
    app.wait_for("Lose reply").unwrap();
    app.press("Close editor fixture").unwrap();
    app.press("Lose reply").unwrap();
    app.wait_for("List 海 · Writes 1 · Reads 1").unwrap();
    for (locale, acknowledge) in [
        ("en", "Checked comments, return to editing"),
        ("fr", "Commentaires vérifiés, reprendre la rédaction"),
        ("ru", "Комментарии проверены, вернуться к редактированию"),
        ("zh", "已核对，返回编辑"),
    ] {
        app.press("Fixture language").unwrap();
        app.choose_menu_item(locale).unwrap();
        app.press("Open editor fixture").unwrap();
        app.wait_for(acknowledge).unwrap();
        app.wait_for("海").unwrap();
        app.press("Close editor fixture").unwrap();
    }
    app.press("Open editor fixture").unwrap();
    app.wait_for("已核对，返回编辑").unwrap();
    app.press("已核对，返回编辑").unwrap();
    app.wait_for("评论草稿").unwrap();
    app.wait_for("List 海 · Writes 1 · Reads 1").unwrap();

    use nsh_core::{geometry::Size, prelude::px};
    app.set_viewport(Size::new(px(390.0), px(844.0))).unwrap();
    app.clear("id:comment-draft").unwrap();
    let mut paste = nsh_core::PasteEvent::default();
    paste.text = "🌊".repeat(140);
    app.paste("id:comment-draft", &paste).unwrap();
    app.wait_for("140/140").unwrap();
    let disabled = |app: &nsh_testing::Headless| app.screen().accessibility_state("id:comment-send").unwrap().disabled;
    assert!(!disabled(&app));
    app.type_text("id:comment-draft", "海").unwrap();
    app.wait_for("141/140").unwrap();
    assert!(disabled(&app));
    app.clear("id:comment-draft").unwrap();

    for (picker, first, second, next_row) in [
        ("id:comment-emoji", "id:comment-emoji-normal", "id:comment-emoji-surprise", "id:comment-emoji-happy"),
        ("id:comment-stickers", "id:comment-stamp-301", "id:comment-stamp-302", "id:comment-stamp-305"),
    ] {
        app.press(picker).unwrap();
        app.wait_for(first).unwrap();
        let bounds = |id| app.screen().layout(id).unwrap().unwrap().bounds;
        let (a, b, c) = (bounds(first), bounds(second), bounds(next_row));
        assert_eq!(a.origin.y, b.origin.y);
        assert!(b.origin.x.0 >= a.origin.x.0 + a.size.width.0);
        assert!(c.origin.y.0 >= a.origin.y.0 + a.size.height.0);
        assert!(a.size.width.0 >= 44.0 && a.size.height.0 >= 44.0);
        app.press(first).unwrap();
        app.wait_for("8/140").unwrap();
    }
    app.wait_for("发送所选贴纸").unwrap();
    app.wait_for("List 海 · Writes 1 · Reads 1").unwrap();
}
