"""Preview four real download paths on a guest Android emulator without saving settings."""
import argparse
import os
from pathlib import Path
import xml.etree.ElementTree as ET
from chapter_turns import Device, PACKAGE, reveal, open_downloads
from navigation_shell import snapshot
from slider_geometry import audit_slider
from settings_observation import labels_for, raw_labels


def switch_state(device, test_id):
    reveal(device, "id:" + test_id)
    xml = device.adb("exec-out", "cat", "/data/local/tmp/pixeval-chapter-window.xml")
    root = next(n for n in ET.fromstring(xml).iter("node") if n.get("resource-id") == test_id)
    switches = [n for n in root.iter("node") if n.get("checkable") == "true"]
    assert len(switches) == 1, (test_id, [n.attrib for n in root.iter("node")])
    return switches[0].get("checked") == "true"


def set_overwrite(device, desired):
    previous = switch_state(device, "download-overwrite")
    if desired != previous:
        device.choose("id:download-overwrite")
        assert switch_state(device, "download-overwrite") == desired
        device.tap(reveal(device, "id:download-save"))
        reveal(device, "已保存下载设置")
    return previous


def selected_format(device, kind):
    test_id = "download-format-" + kind
    reveal(device, "id:" + test_id)
    headings = labels_for("files", {"manga":"files.Manga", "animation":"files.Animation", "novel":"files.Novel"}[kind])
    actual = raw_labels(device, test_id)
    options = {label[len(title)+3:] for label in actual for title in headings if label.startswith(title + " · ")}
    assert len(options) == 1, (test_id, headings, actual)
    return options.pop()


def check(device, mp4=False):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an Android guest test emulator")
    def open_settings():
        device.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
        open_downloads(device)
        device.tap(reveal(device, "普通下载"))
        device.tap(reveal(device, "下载设置"))
    open_settings()
    if mp4:
        original = selected_format(device, "animation")
        def select(target):
            device.tap(reveal(device, "id:download-format-animation"))
            device.choose(target)
            device.tap(reveal(device, "保存下载设置"))
            reveal(device, "已保存下载设置")
        try:
            select("MP4")
            open_settings()
            assert selected_format(device, "animation") == "MP4"
            print(device.serial, "saved the host MP4 option and reopened it after process restart")
        finally:
            open_settings()
            current = selected_format(device, "animation")
            if current != original:
                select(original)
        return
    for kind, choice in [("manga", "CBZ"), ("animation", "GIF"), ("novel", "EPUB")]:
        device.tap(reveal(device, "id:download-format-" + kind))
        device.choose(choice)
        assert selected_format(device, kind) == choice
    device.tap(reveal(device, "预览四类路径"))
    reveal(device, "id:download-examples")
    width, height = device.input_size()
    expected = [([t.split("%{path}")[0] for t in labels_for("settings-ui", key)], ext) for key, ext in
                [("settingsUi.IllustrationPath", ".jpg"), ("settingsUi.MangaPath", ".cbz"), ("settingsUi.NovelPath", ".epub")]]
    expected.append((["Ugoira · "], ".gif"))
    for _ in range(5):
        device.screen()
        screen = raw_labels(device, "download-examples")
        if all(any(label.startswith(tuple(prefixes)) and label.endswith(ext) for label in screen)
               for prefixes, ext in expected):
            if out := os.environ.get("PIXEVAL_UI_EVIDENCE"):
                snapshot(device, Path(out), "download-path-preview", ids=("download-examples",))
            before = switch_state(device, "download-overwrite")
            device.choose("id:download-overwrite")
            assert switch_state(device, "download-overwrite") != before
            device.choose("id:download-overwrite")
            assert switch_state(device, "download-overwrite") == before
            if out:
                snapshot(device, Path(out), "download-overwrite", ids=("download-overwrite",))
                audit_slider(device, "download-concurrency", Path(out), "download-concurrency")
            print(device.serial, "four file paths match the selected original, CBZ, GIF and EPUB formats")
            return
        device.shell("input", "swipe", str(width // 2), str(height * 4 // 5), str(width // 2), str(height // 3), "300")
    raise RuntimeError("Missing expected paths: " + str(list(screen)))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--mp4", action="store_true", help="check that the installed host registers its encoder")
    args = parser.parse_args()
    check(Device(args.serial), args.mp4)
