"""Check real accessibility focus and queue activation with TalkBack running on a Google APIs AVD."""
import argparse
import base64
import json
import re
import time
import tempfile
from pathlib import Path
from diagnostic_share import build

from chapter_turns import Device, PACKAGE


def check(d):
    service = "com.google.android.marvin.talkback/.TalkBackService"
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated emulator")
    if not d.shell("pm", "path", service.split("/")[0]).startswith("package:"):
        raise RuntimeError("This system image does not include TalkBack")
    keys = ["enabled_accessibility_services", "accessibility_enabled", "touch_exploration_enabled",
            "touch_exploration_granted_accessibility_services"]
    original = {k: d.shell("settings", "get", "secure", k) for k in keys}
    if original[keys[0]] not in ["", "null"]:
        raise RuntimeError("Use a disposable emulator without an active accessibility service")
    suite = service.split("/")[0]
    permission = "android.permission.POST_NOTIFICATIONS"
    record = next((line for line in d.shell("dumpsys", "package", suite).splitlines()
                   if permission + ": granted=" in line), "")
    flags = [arg for flag, arg in [("USER_SET", "user-set"), ("USER_FIXED", "user-fixed")]
             if "granted=false" in record and flag not in record]
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"
    d.shell("am", "start", "-S", "-W", "-n", activity)
    d.wait("普通下载", "阅读已下载的作品")
    try:
        # Keep notifications denied during the test so Android’s first-use permission sheet cannot intercept the gesture.
        if flags:
            d.shell("pm", "set-permission-flags", suite, permission, *flags)
        d.shell("settings", "put", "secure", keys[0], service)
        d.shell("settings", "put", "secure", keys[3], service)
        d.shell("settings", "put", "secure", "accessibility_enabled", "1")
        end = time.monotonic() + 40
        while time.monotonic() < end:
            dump = d.shell("dumpsys", "accessibility")
            if "touchExplorationEnabled=true" in dump and re.search(r"Bound services:.*?TalkBack", dump, re.I | re.S):
                break
            time.sleep(.5)
        else:
            raise RuntimeError("TalkBack did not bind with touch exploration enabled")
        # Ordinary UIAutomator dumps suspend accessibility services. The
        # instrumentation explicitly preserves the bound system screen reader.
        d.shell("am", "start", "-W", "-n", activity)
        package = "io.github.pixeval.tests.accessibility"
        if "package:" + package in d.shell("pm","list","packages",package).splitlines():
            raise RuntimeError("Test package is already installed")
        with tempfile.TemporaryDirectory() as tmp:
            apk = build(Path(tmp), "accessibility-check")
            d.adb("install", "-t", str(apk))
            try:
                catalog = {}
                for source in (Path(__file__).resolve().parents[1] / "locales").glob("*.json"):
                    catalog.update(json.loads(source.read_text(encoding="utf-8")))
                expected = {key: list(catalog.get(key, {"zh": fallback}).values()) for key, fallback in [
                    ("shell.Queue", "普通下载"), ("shell.DownloadedWorks", "阅读已下载的作品"),
                    ("shell.DownloadSettings", "下载设置")]}
                labels = base64.b64encode(json.dumps(expected, ensure_ascii=False).encode()).decode()
                result = d.shell("am","instrument","-w","-e","labels",labels,package + "/.CheckQueue")
                assert "verification=queue accessibility focus, activation and return passed" in result, result
                assert "INSTRUMENTATION_CODE: -1" in result, result
                assert "touchExplorationEnabled=true" in d.shell("dumpsys", "accessibility")
            finally:
                d.adb("uninstall", package)
    finally:
        for key, old in original.items():
            if old in ["", "null"]:
                d.shell("settings", "delete", "secure", key)
            else:
                d.shell("settings", "put", "secure", key, old)
        if flags:
            d.shell("pm", "clear-permission-flags", suite, permission, *flags)
    print(d.serial, "TalkBack enabled: accessibility focus, activation, and system Back passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
