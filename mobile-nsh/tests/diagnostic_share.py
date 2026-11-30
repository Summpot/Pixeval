"""Compare the diagnostic preview with JSON read by an independent Android app."""
import argparse
import json
import os
import shutil
import subprocess
import tempfile
import time
import zipfile
from pathlib import Path

from chapter_turns import Device, PACKAGE, reveal

RECEIVER = "io.github.pixeval.tests.sharereader"


def build(tmp, fixture_name="share-reader", extra_sources=()):
    sdk = Path(os.environ.get("ANDROID_HOME") or os.environ["ANDROID_SDK_ROOT"])
    fixture = Path(__file__).parent / "fixtures" / fixture_name
    build_tools = max((p for p in (sdk / "build-tools").iterdir() if p.name.replace(".", "").isdigit()),
                      key=lambda p: tuple(map(int, p.name.split("."))))
    android = max((p for p in (sdk / "platforms").glob("android-*") if p.name[8:].isdigit()),
                  key=lambda p: int(p.name[8:])) / "android.jar"

    def run(name, *args):
        program = shutil.which(name, path=str(build_tools)) or shutil.which(name)
        if not program:
            raise RuntimeError(f"Missing SDK or JDK tool: {name}")
        subprocess.run([program, *map(str, args)], check=True, cwd=tmp, stdout=subprocess.DEVNULL)

    classes = tmp / "classes"
    classes.mkdir()
    run("javac", "--release", "8", "-classpath", android, "-d", classes, *sorted(fixture.resolve().glob("*.java")), *extra_sources)
    run("jar", "cf", "reader.jar", "-C", classes, ".")
    run("d8", "--min-api", "26", "--lib", android, "--output", tmp, "reader.jar")
    run("aapt2", "link", "-I", android, "--manifest", fixture.resolve() / "AndroidManifest.xml", "-o", "unsigned.apk")
    with zipfile.ZipFile(tmp / "unsigned.apk", "a") as apk:
        apk.write(tmp / "classes.dex", "classes.dex")
    run("zipalign", "-f", "4", "unsigned.apk", "aligned.apk")
    # This key signs only the disposable, networkless test recipient.
    run("keytool", "-genkeypair", "-keystore", "fixture.p12", "-storepass", "fixturepass",
        "-keyalg", "RSA", "-alias", "fixture", "-dname", "CN=Pixeval test", "-validity", "1")
    run("apksigner", "sign", "--ks", "fixture.p12", "--ks-pass", "pass:fixturepass",
        "--out", "reader.apk", "aligned.apk")
    return tmp / "reader.apk"


def visible_report(d):
    width, height = d.screenshot().size
    for _ in range(10):
        for label in d.screen():
            if label.startswith("{") and '"created_unix"' in label:
                return json.loads(label)
            if label.startswith("Read failed:"):
                raise RuntimeError(label)
        d.shell("input", "swipe", str(width//2), str(int(height*.75)),
                str(width//2), str(int(height*.37)), "300")
    raise RuntimeError("The diagnostic JSON was not visible")


def check(d):
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated emulator")
    if "package:" + RECEIVER in d.shell("pm", "list", "packages", RECEIVER).splitlines():
        raise RuntimeError("The test recipient already exists on this emulator")
    with tempfile.TemporaryDirectory() as folder:
        apk = build(Path(folder))
        if "Success" not in d.adb("install", str(apk)):
            raise RuntimeError("Cannot install the test recipient")
        try:
            d.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
            d.choose("更多")
            d.tap(reveal(d, "导航 · 设置"))
            d.tap(reveal(d, "关于与反馈"))
            d.tap(reveal(d, "查看诊断日志"))
            expected = visible_report(d)
            assert expected["schema"] == 1 and expected["os"] == "android"
            d.tap(reveal(d, "导出诊断日志"))
            end = time.monotonic() + 35
            while time.monotonic() < end:
                screen = d.screen()
                target = next((bounds for label, bounds in screen.items() if "Pixeval URI check" in label), None)
                if target:
                    d.tap(target)
                    break
                width, height = d.screenshot().size
                d.shell("input", "swipe", str(width//2), str(int(height*.76)), str(width//2), str(int(height*.22)), "350")
            else:
                raise RuntimeError("Android did not offer the test recipient")
            received = visible_report(d)
            assert received == expected
            print(d.serial, "independent app read the granted content URI and all diagnostic fields matched the preview")
        finally:
            d.adb("uninstall", RECEIVER)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
