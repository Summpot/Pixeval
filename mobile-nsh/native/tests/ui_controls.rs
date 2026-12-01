mod common;

#[test]
fn dismissing_the_sheet_discards_edits_and_applying_commits_them() {
    let profile = tempfile::tempdir().unwrap();
    let mut app = common::start_entry_on(
        profile.path(),
        "../tests/fixtures/SheetForm.tsx",
        Some(nsh_core::platform::Os::Android),
    );
    app.wait_for("Saved off").unwrap();
    app.press("List").unwrap();
    app.wait_for("List view").unwrap();
    app.press("Edit").unwrap();
    app.wait_for("Draft off").unwrap();
    app.press("Enable previews").unwrap();
    app.wait_for("Draft on").unwrap();
    app.back().unwrap();
    app.wait_for("Edit").unwrap();
    app.press("Edit").unwrap();
    app.wait_for("Draft off").unwrap();
    app.press("Enable previews").unwrap();
    app.wait_for("Draft on").unwrap();
    app.press("Apply").unwrap();
    app.wait_for("Saved on").unwrap();
    app.press("Edit").unwrap();
    app.wait_for("Draft on").unwrap();
    app.back().unwrap();
    app.wait_for("List view").unwrap();
}
