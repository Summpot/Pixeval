"""Preview four real download paths on a guest Android emulator without saving settings."""
import argparse
from chapter_turns import Device, PACKAGE, reveal, open_downloads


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
        original = next(label for label in device.wait("预览四类路径") if label.startswith(prefix))
        def select(current, target):
            device.choose(current)
            device.choose(target)
            device.tap(reveal(device, "保存下载设置"))
            reveal(device, "已保存下载设置")
        try:
            select(original, "MP4")
            open_settings()
            device.wait(prefix + "MP4")
            print(device.serial, "saved the host MP4 option and reopened it after process restart")
        finally:
            open_settings()
            current = next(label for label in device.wait("预览四类路径") if label.startswith(prefix))
            if current != original:
                select(current, original.removeprefix(prefix))
        return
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
    parser.add_argument("--mp4", action="store_true", help="check that the installed host registers its encoder")
    args = parser.parse_args()
    check(Device(args.serial), args.mp4)
