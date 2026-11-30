use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn jdk(tool: &str) -> Command {
    let program = format!("{tool}{}", env::consts::EXE_SUFFIX);
    Command::new(env::var_os("JAVA_HOME").map_or_else(
        || PathBuf::from(&program),
        |home| Path::new(&home).join("bin").join(&program),
    ))
}

fn run(command: &mut Command) {
    let status = command
        .status()
        .expect("could not start Android Java build tool");
    assert!(
        status.success(),
        "Android share receiver build failed: {command:?}"
    );
}

fn main() {
    let source = "../android/src/PixevalTextShare.java";
    let image = "../android/src/PixevalImageShare.java";
    let album = "../android/src/PixevalAlbum.java";
    let publication = "../android/src/TreePublication.java";
    println!("cargo:rerun-if-changed={publication}");
    let folder = "../android/src/PixevalFolder.java";
    let mp4 = "../android/src/PixevalMp4.java";
    let timing = "../android/src/PixevalMp4Timing.java";
    let proxy = "../android/src/PixevalProxy.java";
    println!("cargo:rerun-if-changed={proxy}");
    println!("cargo:rerun-if-changed={timing}");
    println!("cargo:rerun-if-changed={mp4}");
    println!("cargo:rerun-if-changed={folder}");
    println!("cargo:rerun-if-changed={album}");
    println!("cargo:rerun-if-changed=../android/AndroidManifest.xml");
    println!("cargo:rerun-if-changed={source}");
    println!("cargo:rerun-if-changed={image}");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("android") {
        return;
    }
    for name in ["JAVA_HOME", "ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    let sdk = env::var_os("ANDROID_HOME")
        .or_else(|| env::var_os("ANDROID_SDK_ROOT"))
        .expect("set ANDROID_HOME to the Android SDK used by NSH");
    let platform = fs::read_dir(Path::new(&sdk).join("platforms"))
        .expect("Android SDK platforms directory")
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let api: u32 = name
                .to_str()?
                .strip_prefix("android-")?
                .split('.')
                .next()?
                .parse()
                .ok()?;
            let jar = entry.path().join("android.jar");
            (api >= 26 && jar.is_file()).then_some((api, jar))
        })
        .max()
        .expect("install an Android SDK platform for API 26 or later")
        .1;
    let class_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("share-java");
    fs::create_dir_all(&class_dir).unwrap();
    run(jdk("javac")
        .args([
            "-encoding",
            "UTF-8",
            "-g:none",
            "--release",
            "8",
            "-classpath",
        ])
        .arg(platform)
        .arg("-d")
        .arg(&class_dir)
        .args([source, image, album, folder, publication, mp4, timing, proxy]));
    let classes = class_dir.join("classes.jar");
    run(jdk("jar")
        .args([
            "--create",
            "--no-manifest",
            "--date=2000-01-01T00:00:00Z",
            "--file",
        ])
        .arg(&classes)
        .arg("-C")
        .arg(&class_dir)
        .arg("io/github/pixeval/mobile"));
    let output = Path::new("../.nsh/android/pixeval-mobile.aar");
    fs::create_dir_all(output.parent().unwrap()).unwrap();
    let pending = output.with_extension(format!("{}.jar", std::process::id()));
    run(jdk("jar")
        .args([
            "--create",
            "--no-manifest",
            "--date=2000-01-01T00:00:00Z",
            "--file",
        ])
        .arg(&pending)
        .arg("-C")
        .arg("../android")
        .arg("AndroidManifest.xml")
        .arg("-C")
        .arg(&class_dir)
        .arg("classes.jar"));
    if fs::read(output).ok().as_deref() == Some(fs::read(&pending).unwrap().as_slice()) {
        fs::remove_file(pending).unwrap();
    } else {
        fs::rename(&pending, output)
            .expect("could not publish the generated Android share receiver");
    }
    println!("cargo:rerun-if-changed={}", output.display());
}
