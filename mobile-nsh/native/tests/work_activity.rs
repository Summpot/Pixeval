mod common;

use pixeval_mako::{Illustration, Novel, User, WorkEntry};
use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
use pixeval_native::app::mobile_activity::{page, saved, set_saved};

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
    app.wait_for("稍后再看").unwrap();
    app.press("稍后再看").unwrap();
    app.wait_for("Novel 42").unwrap();
    app.press("Novel 42").unwrap();
    app.wait_for("ID · 42").unwrap();
    app.wait_for("复制 ID").unwrap();
    app.back().unwrap();
    app.wait_for("Novel 42").unwrap();
    app.back().unwrap();
    app.press("浏览历史").unwrap();
    app.wait_for("Novel 42").unwrap();
    app.wait_for("Artwork 42").unwrap();
    drop(app);
    let session = open();
    set_saved(&session, true, 42, false).unwrap();
    assert!(!saved(&session, true, 42).unwrap());
    assert_eq!(page(&session, true, None).unwrap().0.len(), 0);
    assert_eq!(page(&session, false, None).unwrap().0.len(), 40);
}
