mod common;

#[test]
fn blocked_authors_survive_reopen_and_duplicate_ids_remain_one_record() {
    let root = tempfile::tempdir().unwrap();
    let uid = "9007199254740993";
    let open = || {
        let mut app = common::start(root.path());
        app.wait_for_within("本地作品流", std::time::Duration::from_secs(30)).unwrap();
        app.wait_for("屏蔽作者").unwrap();
        app.press("屏蔽作者").unwrap();
        app
    };
    let mut app = open();
    app.wait_for("暂无屏蔽作者").unwrap();
    for _ in 0..2 {
        app.type_text("id:blocked-uid", uid).unwrap();
        app.press("添加屏蔽").unwrap();
        app.wait_for(&format!("UID · {uid}")).unwrap();
    }
    drop(app);
    let mut app = open();
    app.wait_for(&format!("UID · {uid}")).unwrap();
    app.press(&format!("解除屏蔽 {uid}")).unwrap();
    app.wait_for("暂无屏蔽作者").unwrap();
}
