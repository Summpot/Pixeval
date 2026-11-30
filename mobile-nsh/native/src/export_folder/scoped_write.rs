use cap_std::{
    ambient_authority,
    fs::{Dir, OpenOptions},
};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, Read, Seek, Write},
    path::{Component, Path},
    sync::atomic::{AtomicU64, Ordering},
};

#[derive(Clone, Copy)]
pub(super) enum Collision {
    Keep,
    Replace,
    Number,
}
static SERIAL: AtomicU64 = AtomicU64::new(1);

// Operate relative to an open directory. Nested paths and symlinks cannot
// escape the security-scoped root while a provider is coordinating a write.
pub(super) fn save(
    root: &Path,
    relative: &str,
    source: &mut File,
    collision: Collision,
) -> io::Result<(String, bool)> {
    let path = Path::new(relative);
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "Invalid export path");
    if path
        .components()
        .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err(invalid());
    }
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(invalid)?;
    let parent = path.parent().ok_or_else(invalid)?;
    let root = Dir::open_ambient_dir(root, ambient_authority())?;
    let dir = if parent.as_os_str().is_empty() {
        root
    } else {
        root.create_dir_all(parent)?;
        root.open_dir(parent)?
    };
    if matches!(collision, Collision::Keep) && dir.symlink_metadata(name).is_ok_and(|m| m.is_file())
    {
        return Ok((relative.into(), false));
    }
    let (stage, mut output) = loop {
        let stage = format!(
            ".pixeval-{}-{}.part",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::Relaxed)
        );
        let mut options = OpenOptions::new();
        options.create_new(true).read(true).write(true);
        match dir.open_with(&stage, &options) {
            Ok(file) => break (stage, file.into_std()),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let result = (|| {
        let size = source.metadata()?.len();
        let mut digest = Sha256::new();
        let mut buf = [0u8; 32768];
        let mut copied = 0u64;
        loop {
            let n = source.read(&mut buf)?;
            if n == 0 {
                break;
            }
            digest.update(&buf[..n]);
            output.write_all(&buf[..n])?;
            copied += n as u64;
        }
        output.sync_all()?;
        output.rewind()?;
        let mut verified = Sha256::new();
        loop {
            let n = output.read(&mut buf)?;
            if n == 0 {
                break;
            }
            verified.update(&buf[..n]);
        }
        if copied != size || digest.finalize() != verified.finalize() {
            return Err(io::Error::other("Incomplete export"));
        }
        drop(output);
        if matches!(collision, Collision::Replace) {
            dir.rename(&stage, &dir, name)?;
            return Ok((relative.into(), true));
        }
        for number in 1.. {
            let candidate = if number == 1 {
                name.to_owned()
            } else {
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .ok_or_else(invalid)?;
                match path.extension().and_then(|s| s.to_str()) {
                    Some(ext) => format!("{stem} ({number}).{ext}"),
                    None => format!("{stem} ({number})"),
                }
            };
            match publish_new(&dir, &stage, &candidate) {
                Ok(()) => return Ok((parent.join(candidate).to_string_lossy().into_owned(), true)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                    if matches!(collision, Collision::Keep) {
                        return if dir.symlink_metadata(&candidate)?.is_file() {
                            Ok((relative.into(), false))
                        } else {
                            Err(e)
                        };
                    }
                }
                Err(e) => return Err(e),
            }
        }
        unreachable!()
    })();
    let _ = dir.remove_file(stage);
    result
}

#[cfg(target_os = "ios")]
fn publish_new(dir: &Dir, stage: &str, name: &str) -> io::Result<()> {
    use rustix::fs::{RenameFlags, renameat_with};
    renameat_with(dir, stage, dir, name, RenameFlags::NOREPLACE).map_err(Into::into)
}

#[cfg(all(test, not(target_os = "ios")))]
fn publish_new(dir: &Dir, stage: &str, name: &str) -> io::Result<()> {
    dir.hard_link(stage, dir, name)
}

#[cfg(test)]
#[test]
fn scoped_publication_checks_names_bytes_and_collisions() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("granted");
    std::fs::create_dir(&root).unwrap();
    let source = parent.path().join("private");
    std::fs::write(&source, b"new data").unwrap();
    let write = |path, mode| save(&root, path, &mut File::open(&source).unwrap(), mode);
    assert!(write("../outside", Collision::Replace).is_err());
    let name = "作者/第 1 章.epub";
    assert!(write(name, Collision::Keep).unwrap().1);
    std::fs::write(root.join(name), b"old data").unwrap();
    assert!(!write(name, Collision::Keep).unwrap().1);
    let (numbered, _) = write(name, Collision::Number).unwrap();
    assert!(Path::new(&numbered).ends_with("第 1 章 (2).epub"));
    assert_eq!(std::fs::read(root.join(&numbered)).unwrap(), b"new data");
    assert_eq!(std::fs::read(root.join(name)).unwrap(), b"old data");
    assert!(write(name, Collision::Replace).unwrap().1);
    assert_eq!(std::fs::read(root.join(name)).unwrap(), b"new data");
    assert_eq!(std::fs::read_dir(root.join("作者")).unwrap().count(), 2);
}
