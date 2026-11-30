"""Preview four real download paths on a guest Android emulator without saving settings."""
import argparse
from chapter_turns import Device, PACKAGE


def check(device):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an Android guest test emulator")
    device.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
    device.choose("普通下载")
    device.choose("下载设置")
    for prefix, choice in [("漫画格式 · ", "CBZ"), ("Ugoira 格式 · ", "GIF"), ("小说格式 · ", "EPUB")]:
        screen = device.screen()
        button = next(label for label in screen if label.startswith(prefix))
        device.tap(screen[button])
        device.choose(choice)
        device.wait(prefix + choice)
    device.choose("预览四类路径")
    width, height = device.screenshot().size
    for _ in range(5):
        screen = device.screen()
        if all(any(label.startswith(prefix) and label.endswith(ext) for label in screen)
               for prefix, ext in [("插画 · ", ".jpg"), ("漫画 · ", ".cbz"), ("Ugoira · ", ".gif"), ("小说 · ", ".epub")]):
            print(device.serial, "four file paths match the selected original, CBZ, GIF and EPUB formats")
            return
        device.shell("input", "swipe", str(width // 2), str(height * 4 // 5), str(width // 2), str(height // 3), "300")
    raise RuntimeError("Missing expected paths: " + str(list(screen)))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
