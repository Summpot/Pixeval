use super::share_key;
use std::io::ErrorKind;
use std::path::Path;

pub(super) fn next(root: &Path) -> Result<Option<String>, String> {
    let mut first = None;
    for (dir, kind) in [
        ("pending-image-shares", "image"),
        ("pending-text-shares", "text"),
    ] {
        let files = match std::fs::read_dir(root.join(dir)) {
            Ok(files) => files,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(e.to_string()),
        };
        for file in files {
            let file = file.map_err(|e| e.to_string())?;
            let name = file.file_name().to_string_lossy().into_owned();
            if !share_key(&name) || !file.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            let Ok(time) = file.metadata().and_then(|s| s.modified()) else {
                continue;
            };
            let item = (time, format!("pixeval://shared-{kind}/{name}"));
            if first.as_ref().is_none_or(|old| &item < old) {
                first = Some(item);
            }
        }
    }
    Ok(first.map(|(_, url)| url))
}

#[test]
fn completed_inputs_survive_reopen_and_are_consumed_one_at_a_time() {
    let dir = tempfile::tempdir().unwrap();
    assert!(next(dir.path()).unwrap().is_none());
    let key = "deadbeef-0000-0000-0000-000000000012";
    let text = dir.path().join("pending-text-shares");
    std::fs::create_dir(&text).unwrap();
    std::fs::write(text.join(".in-progress"), "partial").unwrap();
    std::fs::create_dir(text.join("deadbeef-0000-0000-0000-000000000001")).unwrap();
    std::fs::write(text.join(key), "https://www.pixiv.net/artworks/17").unwrap();
    let link = format!("pixeval://shared-text/{key}");
    assert_eq!(next(dir.path()).unwrap().as_deref(), Some(link.as_str()));
    assert_eq!(next(dir.path()).unwrap().as_deref(), Some(link.as_str()));
    assert_eq!(
        super::take_shared_text(dir.path(), key)
            .unwrap()
            .unwrap()
            .id,
        "17"
    );
    assert!(next(dir.path()).unwrap().is_none());
    let image = dir.path().join("pending-image-shares");
    std::fs::create_dir(&image).unwrap();
    std::fs::write(image.join(key), b"example").unwrap();
    assert_eq!(
        next(dir.path()).unwrap(),
        Some(format!("pixeval://shared-image/{key}"))
    );
}
