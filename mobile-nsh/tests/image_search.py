"""Verify that Android's document picker selects a picture before SauceNAO submission."""
import argparse
import tempfile
import uuid
from pathlib import Path
from PIL import Image
from chapter_turns import Device, PACKAGE


def check(device):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated Android emulator")
    name = "nsh-image-search-" + uuid.uuid4().hex[:8] + ".png"
    remote = "/sdcard/Download/" + name
    with tempfile.TemporaryDirectory() as tmp:
        source = Path(tmp) / name
        Image.new("RGB", (40, 24), (220, 30, 10)).save(source)
        device.adb("push", str(source), remote)
    try:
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
        if name not in device.wait("Show roots"):
            device.choose("Show roots")
            device.choose("Downloads")
        device.choose(name)
        device.wait(name)
        device.choose("选择图片")
        device.wait("Show roots")
        device.shell("input", "keyevent", "4")
        device.wait(name, "已取消选择")
        print(device.serial, "selected image with system picker, cancel retained selection, missing key identified")
    finally:
        device.shell("rm", "-f", remote)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
