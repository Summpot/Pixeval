"""Exercise chapter-sheet dismissal while Android's accessibility client stays connected."""
import argparse
import subprocess
import threading
import time

from PIL import ImageChops, ImageStat
from chapter_turns import BOOK, Device, first_chapter


def check(device, count):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use a disposable Android emulator")
    device.adb("push", str(BOOK), "/sdcard/Download/" + BOOK.name)
    first_chapter(device)
    device.choose("下一页")
    controls = device.wait("目录 · 2 / 75", "打开小说目录")
    footer = controls["打开小说目录"]
    x = str((footer[0] + footer[2]) // 2)
    device.shell("input", "swipe", x, str(int(footer[1] * .8)), x, str(int(footer[1] * .3)), "450")
    time.sleep(1.5)

    def frame():
        image = device.screenshot()
        return image.crop((0, int(image.height * .15), image.width, int(image.height * .88)))

    reference = frame()

    def wait_for_frame(opened):
        deadline = time.monotonic() + 10
        while time.monotonic() < deadline:
            difference = ImageStat.Stat(ImageChops.difference(reference, frame())).mean[0]
            if (opened and difference > 12) or (not opened and difference <= 1):
                return
        raise RuntimeError("The contents sheet did not open or the same reader pixels did not return")

    # The stock event listener stays attached while the dialog is removed. A
    # second uiautomator dump would open a new connection, so observe the UI
    # with the actual rendered pixels until this client has detached.
    events = subprocess.Popen(["adb", "-s", device.serial, "shell", "uiautomator", "events"],
                              stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    observed = threading.Event()
    def observe():
        for line in events.stdout:
            if b"EventType:" in line:
                observed.set()
    threading.Thread(target=observe, daemon=True).start()
    try:
        time.sleep(1)
        for _ in range(count):
            observed.clear()
            device.tap(footer)
            wait_for_frame(True)
            if not observed.wait(5):
                raise RuntimeError("The Android accessibility client received no sheet events")
            device.shell("input", "keyevent", "4")
            wait_for_frame(False)
            if events.poll() is not None:
                raise RuntimeError("Accessibility connection ended during the test")
    finally:
        events.terminate()
        events.wait(timeout=10)
    device.wait("目录 · 2 / 75")
    print(device.serial, count, "contents dismissals returned to the same reader pixels with accessibility connected")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--repeat", type=int, default=20)
    args = parser.parse_args()
    check(Device(args.serial), args.repeat)
