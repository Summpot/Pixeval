mod android_vectors;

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
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("ios") {
        println!("cargo:rerun-if-changed=../ios/PixevalAlbum.m");
        println!("cargo:rerun-if-changed=../ios/PixevalDocument.m");
        println!("cargo:rerun-if-changed=../ios/PixevalProxy.m");
        println!("cargo:rerun-if-changed=../ios/PixevalFolder.m");
        println!("cargo:rerun-if-changed=../ios/PixevalMp4.m");
        cc::Build::new().files(["../ios/PixevalAlbum.m", "../ios/PixevalDocument.m", "../ios/PixevalProxy.m", "../ios/PixevalFolder.m", "../ios/PixevalMp4.m"])
            .flag("-fobjc-arc").compile("pixeval_files");
        for framework in ["AVFoundation", "CoreMedia", "CoreVideo", "CoreGraphics", "ImageIO"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
        println!("cargo:rustc-link-lib=framework=CFNetwork");
        println!("cargo:rustc-link-lib=framework=UniformTypeIdentifiers");
        println!("cargo:rustc-link-lib=framework=UIKit");
        println!("cargo:rustc-link-lib=framework=Photos");
        println!("cargo:rustc-link-lib=framework=Foundation");
        build_ios_share();
        return;
    }
    let chapter_list = "../android/src/PixevalChapterList.java";
    println!("cargo:rerun-if-changed={chapter_list}");
    let vector_icon = "../android/src/PixevalVectorIcon.java";
    println!("cargo:rerun-if-changed={vector_icon}");
    println!("cargo:rerun-if-changed=../assets/icons");
    let source = "../android/src/PixevalTextShare.java";
    let download_service = "../android/src/PixevalDownloadService.java";
    let subscription_job = "../android/src/PixevalSubscriptionJob.java";
    println!("cargo:rerun-if-changed={subscription_job}");
    println!("cargo:rerun-if-changed={download_service}");
    let image = "../android/src/PixevalImageShare.java";
    let album = "../android/src/PixevalAlbum.java";
    let publication = "../android/src/TreePublication.java";
    println!("cargo:rerun-if-changed={publication}");
    let folder = "../android/src/PixevalFolder.java";
    let mp4 = "../android/src/PixevalMp4.java";
    let timing = "../android/src/PixevalMp4Timing.java";
    let proxy = "../android/src/PixevalProxy.java";
    let appearance = "../android/src/PixevalAppearance.java";
    println!("cargo:rerun-if-changed={appearance}");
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
    // javac leaves removed classes behind when a Cargo output directory is reused.
    let scratch = tempfile::tempdir_in(env::var_os("OUT_DIR").expect("Cargo OUT_DIR"))
        .expect("create temporary Android Java output");
    let class_dir = scratch.path();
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
        .arg(class_dir)
        .args([source, image, album, folder, publication, mp4, timing, proxy, appearance, download_service, subscription_job, vector_icon, chapter_list]));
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
        .arg(class_dir)
        .arg("io/github/pixeval/mobile"));
    let output = Path::new("../.nsh/android/pixeval-mobile.aar");
    fs::create_dir_all(output.parent().unwrap()).unwrap();
    let pending = output.with_extension(format!("{}.jar", std::process::id()));
    let resources = android_vectors::generate(Path::new("../assets/icons"), class_dir);
    // R.txt records the library's drawable names. AAPT2 assigns final IDs when linking the app.
    let mut symbols = String::new();
    for resource in &resources {
        let name = Path::new(resource).file_stem().unwrap().to_str().unwrap();
        symbols.push_str(&format!("int drawable {name} 0x00000000\n"));
    }
    fs::write(class_dir.join("R.txt"), symbols).expect("write vector resource symbols");
    let mut aar = jdk("jar");
    aar.args(["--create", "--no-manifest", "--date=2000-01-01T00:00:00Z", "--file"])
        .arg(&pending)
        .arg("-C")
        .arg("../android")
        .arg("AndroidManifest.xml")
        .arg("-C")
        .arg(class_dir)
        .arg("classes.jar")
        .arg("-C")
        .arg(class_dir)
        .arg("R.txt");
    for resource in resources {
        aar.arg("-C").arg(class_dir).arg(resource);
    }
    run(&mut aar);
    if fs::read(output).ok().as_deref() == Some(fs::read(&pending).unwrap().as_slice()) {
        fs::remove_file(pending).unwrap();
    } else {
        fs::rename(&pending, output)
            .expect("could not publish the generated Android share receiver");
    }
    println!("cargo:rerun-if-changed={}", output.display());
}

fn build_ios_share() {
    let source = "../ios/share/PixevalShareController.m";
    let plist = "../ios/share/Info.plist";
    println!("cargo:rerun-if-changed={source}");
    println!("cargo:rerun-if-changed={plist}");
    println!("cargo:rerun-if-env-changed=IPHONEOS_DEPLOYMENT_TARGET");
    let target = env::var("TARGET").expect("Cargo target");
    let simulator = target.ends_with("-sim") || target.starts_with("x86_64");
    let (sdk, platform) = if simulator { ("iphonesimulator", "iPhoneSimulator") } else { ("iphoneos", "iPhoneOS") };
    let arch = if target.starts_with("aarch64-") { "arm64" } else { "x86_64" };
    let minimum = env::var("IPHONEOS_DEPLOYMENT_TARGET").unwrap_or_else(|_| "15.0".into());
    let suffix = if simulator { "-simulator" } else { "" };
    let bundle = Path::new("../.nsh/ios").join(sdk).join("PixevalShare.appex");
    fs::create_dir_all(&bundle).expect("create iOS share bundle");
    let output = Command::new("xcrun").args(["--sdk", sdk, "clang", "-target",
        &format!("{arch}-apple-ios{minimum}{suffix}"), "-fobjc-arc", "-fapplication-extension",
        "-framework", "UIKit", "-framework", "Foundation", "-framework", "ImageIO",
        "-framework", "CoreGraphics", "-Wl,-e,_NSExtensionMain", source, "-o"])
        .arg(bundle.join("PixevalShare")).status().expect("start Xcode share extension compiler");
    assert!(output.success(), "building PixevalShare.appex failed");
    let info = fs::read_to_string(plist).expect("read extension Info.plist")
        .replace("PLATFORM_NAME", platform).replace("DEPLOYMENT_TARGET", &minimum);
    fs::write(bundle.join("Info.plist"), info).expect("write share extension Info.plist");
}
