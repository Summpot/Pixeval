"""Check real accessibility focus and queue activation with TalkBack running on a Google APIs AVD."""
import argparse
import base64
import json
import re
import subprocess
import time
import tempfile
from pathlib import Path
from diagnostic_share import build

from chapter_turns import Device, PACKAGE, open_downloads, open_settings, reveal


def check(d, scenario="queue", evidence=None):
    service = "com.google.android.marvin.talkback/.TalkBackService"
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated emulator")
    if not d.shell("pm", "path", service.split("/")[0]).startswith("package:"):
        raise RuntimeError("This system image does not include TalkBack")
    keys = ["enabled_accessibility_services", "accessibility_enabled", "touch_exploration_enabled",
            "touch_exploration_granted_accessibility_services"]
    original = {k: d.shell("settings", "get", "secure", k) for k in keys}
    if evidence:
        evidence.mkdir(parents=True, exist_ok=True)
        (evidence / "original-settings.json").write_text(json.dumps(original, indent=2), encoding="utf-8")
    if original[keys[0]] not in ["", "null"]:
        raise RuntimeError("Use a disposable emulator without an active accessibility service")
    suite = service.split("/")[0]
    permission = "android.permission.POST_NOTIFICATIONS"
    record = next((line for line in d.shell("dumpsys", "package", suite).splitlines()
                   if permission + ": granted=" in line), "")
    flags = [arg for flag, arg in [("USER_SET", "user-set"), ("USER_FIXED", "user-fixed")]
             if "granted=false" in record and flag not in record]
    activity = d.package + "/com.longbridge.nsh.AppActivity"
    if scenario not in ("reader", "comments"):
        d.shell("am", "start", "-S", "-W", "-n", activity)
        d.wait("更多", "账号 · 本地访客")
    if scenario == "queue":
        open_downloads(d)
        d.wait("普通下载", "订阅下载")
    elif scenario == "editor":
        open_settings(d)
        d.tap(reveal(d, "自定义导航"))
        d.wait("编排 · 推荐")
    elif scenario == "search":
        d.tap(reveal(d, "导航 · 搜索"))
        reveal(d, "登录以查看热门标签和联想")
        reveal(d, "搜索条件")
    elif scenario == "detail":
        d.shell("am", "start", "-W", "-a", "android.intent.action.VIEW",
                "-d", "pixeval://series/novel/91", "-p", PACKAGE)
        d.wait("ID · 91", "登录以查看此条目")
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
            # Android 8 calls this section "services"; newer releases use "Bound services".
            bound = (re.search(r"^\s*services:\s*\{Service\[label=TalkBack\b", dump, re.M | re.I)
                     or re.search(r"Bound services:.*?TalkBack", dump, re.I | re.S))
            if "touchExplorationEnabled=true" in dump and bound:
                if evidence:
                    (evidence / "bound-service.txt").write_text(dump, encoding="utf-8")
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
                expected = {key: list(catalog[key].values()) for key in (
                    "shell.Queue", "shell.Subscriptions", "homeUi.Welcome", "shell.DownloadSettings", "settingsUi.Formats")}
                if scenario == "editor":
                    for key in ("navigation.Edit", "navigation.Down"):
                        expected[key] = list(catalog[key].values())
                    expected["recommendedRow"] = [
                        pattern.replace("%{name}", catalog["navigation.WorkRecommended"][lang])
                        for lang, pattern in catalog["navigation.EditItem"].items()]
                elif scenario == "search":
                    for key in ("search.Filters", "search.ApplyFilters", "search.Newest", "search.Oldest"):
                        expected[key] = list(catalog[key].values())
                elif scenario == "reader":
                    for key in ("reader.PrevPage", "reader.NextPage", "reader.OpenContents"):
                        expected[key] = list(catalog[key].values())
                    for page in (1, 2):
                        expected["chapter" + str(page)] = [v.replace("%{page}", str(page)).replace("%{total}", "75")
                                                           for v in catalog["reader.ContentsPage"].values()]
                    expected["secondRow"] = [v.replace("%{page}", "2").replace("%{title}", "Chapter 02")
                                             for v in catalog["reader.PageTitle"].values()]
                elif scenario == "comments":
                    for key in ("links.Comments", "comments.ViewReplies"):
                        expected[key] = list(catalog[key].values())
                    expected.update(thread=["Public thread"], reply=["First reply"])
                elif scenario == "detail":
                    for key in ("detailUi.More", "links.CopyLink", "links.ShareLink", "links.SignIn", "account.Browser"):
                        expected[key] = list(catalog[key].values())
                    expected["seriesId"] = ["ID · 91"]
                    expected["copyFeedback"] = list(catalog["links.CopiedLink"].values()) + list(catalog["search.CopyRequested"].values())
                labels = base64.b64encode(json.dumps(expected, ensure_ascii=False).encode()).decode()
                command = ["adb", "-s", d.serial, "shell", "am", "instrument", "-w", "-e", "labels", labels,
                           "-e", "scenario", scenario, "-e", "app", d.package, package + "/.CheckQueue"]
                probe = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                       text=True, encoding="utf-8", timeout=180)
                result = probe.stdout
                if evidence:
                    (evidence / "instrumentation.txt").write_text(result, encoding="utf-8")
                probe.check_returncode()
                assert "verification=" + scenario + " accessibility focus, activation and return passed" in result, result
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
        restored = {key: d.shell("settings", "get", "secure", key) for key in original}
        if evidence:
            (evidence / "restored-settings.json").write_text(json.dumps(restored, indent=2), encoding="utf-8")
        assert restored == original, (original, restored)
    print(d.serial, scenario, "accessibility focus, activation, and system Back passed with TalkBack enabled")


def tablet_editor(d, evidence=None):
    def override(key):
        value = re.search(r"Override [^:]+:\s*(\S+)", d.shell("wm", key))
        return value[1] if value else "reset"
    size, density = override("size"), override("density")
    try:
        d.shell("wm", "density", "160")
        d.shell("wm", "size", "1180x820")
        check(d, "editor", evidence)
    finally:
        d.shell("wm", "size", size)
        d.shell("wm", "density", density)


def narrow_reader(d, evidence=None):
    from text_scale import opened_test_book
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated emulator")
    original = {}
    scale = d.shell("settings", "get", "system", "font_scale")
    for key in ("size", "density"):
        value = re.search(r"Override [^:]+:\s*(\S+)", d.shell("wm", key))
        original[key] = value[1] if value else "reset"
    try:
        d.shell("wm", "size", "390x844")
        d.shell("wm", "density", "160")
        d.shell("settings", "put", "system", "font_scale", "2.0")
        with opened_test_book(d):
            check(d, "reader", evidence)
    finally:
        for key, value in original.items():
            d.shell("wm", key, value)
        if scale in ("", "null"):
            d.shell("settings", "delete", "system", "font_scale")
        else:
            d.shell("settings", "put", "system", "font_scale", scale)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--editor", action="store_true")
    modes.add_argument("--search", action="store_true")
    modes.add_argument("--detail", action="store_true")
    modes.add_argument("--reader", action="store_true")
    parser.add_argument("--evidence", type=Path, help="archive the bound accessibility service, actions and setting restoration")
    args = parser.parse_args()
    device = Device(args.serial)
    if args.editor:
        tablet_editor(device, args.evidence)
    elif args.reader:
        narrow_reader(device, args.evidence)
    else:
        check(device, "detail" if args.detail else "search" if args.search else "queue", args.evidence)
