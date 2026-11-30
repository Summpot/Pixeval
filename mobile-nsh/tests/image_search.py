"""Verify that Android's document picker selects a picture before SauceNAO submission."""
import argparse
import re
import tempfile
import time
import uuid
from pathlib import Path
from PIL import Image
from chapter_turns import Device, PACKAGE
from diagnostic_share import build


def check_share(device):
    sender = "io.github.pixeval.tests.imagesender"
    if "package:" + sender in device.shell("pm", "list", "packages", sender).splitlines():
        raise RuntimeError("The sender fixture is already installed")
    with tempfile.TemporaryDirectory() as tmp:
        device.adb("install", "-t", str(build(Path(tmp), "image-sender")))
        try:
            device.shell("am", "force-stop", PACKAGE)
            for _ in range(2):
                device.shell("am", "start", "-n", sender + "/.Send")
                device.wait("系统分享的图片", "发送图片并检索")
                device.choose("发送图片并检索")
                device.wait("请填写 SauceNAO API 密钥")
                device.shell("input", "keyevent", "4")
                device.wait("本地作品流")
        finally:
            device.adb("uninstall", sender)
    print(device.serial, "external app shared its private image by URI grant on cold and warm starts")


def check(device, share=False):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated Android emulator")
    if share:
        check_share(device)
        return
    name = "nsh-image-search-" + uuid.uuid4().hex[:8] + ".png"
    remote = "/sdcard/Download/" + name
    with tempfile.TemporaryDirectory() as tmp:
        source = Path(tmp) / name
        Image.new("RGB", (40, 24), (220, 30, 10)).save(source)
        device.adb("push", str(source), remote)
    try:
        device.shell("am", "broadcast", "-a", "android.intent.action.MEDIA_SCANNER_SCAN_FILE", "-d", "file://" + remote)
        deadline = time.monotonic() + 35
        row = None
        while not row and time.monotonic() < deadline:
            images = device.shell("content", "query", "--uri", "content://media/external/images/media", "--projection", "_id:_display_name")
            row = re.search(r"_id=(\d+), _display_name=" + re.escape(name), images)
            if not row:
                time.sleep(.5)
        if not row:
            raise RuntimeError("MediaStore did not index the image fixture")
        device.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
        device.wait("本地作品流")
        width, height = device.screenshot().size
        for _ in range(10):
            screen = device.screen()
            if "以图搜图" in screen:
                device.tap(screen["以图搜图"])
                break
            device.shell("input", "swipe", str(width // 2), str(height * 3 // 4),
                         str(width // 2), str(height // 3), "300")
        device.choose("发送图片并检索")
        device.wait("请填写 SauceNAO API 密钥")
        device.choose("选择图片")
        def image_entry(screen):
            return next((box for text, box in screen.items() if text == name or text.startswith(name + ",")), None)
        picker = device.wait("Show roots")
        if not image_entry(picker) and "Images in Downloads" not in picker:
            device.choose("Show roots")
            drawer = device.wait("Open from", "Downloads")
            device.tap(drawer["Downloads"])
        deadline = time.monotonic() + 35
        while time.monotonic() < deadline:
            bounds = image_entry(device.screen())
            if bounds:
                device.tap(bounds)
                break
        device.wait(name, "发送图片并检索")
        device.choose("选择图片")
        device.wait("Show roots")
        device.shell("input", "keyevent", "4")
        device.wait(name, "已取消选择")
        print(device.serial, "selected image with system picker, cancel retained selection, missing key identified")
    finally:
        device.shell("rm", "-f", remote)
        device.shell("am", "broadcast", "-a", "android.intent.action.MEDIA_SCANNER_SCAN_FILE", "-d", "file://" + remote)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--share", action="store_true")
    args = parser.parse_args()
    check(Device(args.serial), args.share)
