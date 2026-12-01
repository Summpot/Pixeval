"""Preview four real download paths on a guest Android emulator without saving settings."""
import argparse
import os
from pathlib import Path
import xml.etree.ElementTree as ET
from chapter_turns import Device, PACKAGE, reveal, open_downloads
from navigation_shell import snapshot
from slider_geometry import audit_slider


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
        prefix = "Ugoira 格式 · "
        def format_label():
            reveal(device, "id:download-format-animation")
            return next(label for label in device.screen() if label.startswith(prefix))
        original = format_label()
        def select(current, target):
            device.tap(reveal(device, current))
            device.choose(target)
            device.tap(reveal(device, "保存下载设置"))
            reveal(device, "已保存下载设置")
        try:
            select(original, "MP4")
            open_settings()
            assert format_label() == prefix + "MP4"
            print(device.serial, "saved the host MP4 option and reopened it after process restart")
        finally:
            open_settings()
            current = format_label()
            if current != original:
                select(current, original.removeprefix(prefix))
        return
    for kind, prefix, choice in [("manga", "漫画格式 · ", "CBZ"), ("animation", "Ugoira 格式 · ", "GIF"), ("novel", "小说格式 · ", "EPUB")]:
        device.tap(reveal(device, "id:download-format-" + kind))
        device.choose(choice)
        device.wait(prefix + choice)
    device.tap(reveal(device, "预览四类路径"))
    reveal(device, "id:download-examples")
    width, height = device.input_size()
    for _ in range(5):
        screen = device.screen()
        if all(any(label.startswith(prefix) and label.endswith(ext) for label in screen)
               for prefix, ext in [("插画 · ", ".jpg"), ("漫画 · ", ".cbz"), ("Ugoira · ", ".gif"), ("小说 · ", ".epub")]):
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
