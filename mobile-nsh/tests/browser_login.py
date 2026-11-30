"""Exercise opening and cancelling system login on a disposable Android guest profile."""
import argparse
import time

from chapter_turns import Device, PACKAGE


def check(device):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an Android test emulator with the guest profile")
    device.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
    device.wait("本地作品流")
    image = device.screenshot()
    x = str(image.width // 2)
    for _ in range(6):
        screen = device.screen()
        if "账号 · 本地访客" in screen:
            device.tap(screen["账号 · 本地访客"])
            break
        device.shell("input", "swipe", x, str(int(image.height * .8)), x, str(int(image.height * .25)), "350")
    else:
        raise RuntimeError("Guest account entry unavailable")
    for attempt in range(2):
        device.choose("使用浏览器登录 Pixiv")
        deadline = time.monotonic() + 20
        while time.monotonic() < deadline:
            focus = device.shell("dumpsys", "window", "windows")
            focused = next((line for line in focus.splitlines() if "mCurrentFocus=" in line), "")
            if "/" in focused and PACKAGE not in focused:
                device.shell("input", "keyevent", "4")
                break
            screen = device.screen()
            if any("授权" in label and ("未能" in label or "取消" in label or "无法" in label) for label in screen):
                break
        else:
            raise RuntimeError("The sign-in action neither launched nor returned an error")
        screen = device.wait("当前资料 · 本地访客", "使用浏览器登录 Pixiv")
        if not any("授权" in label and ("未能" in label or "取消" in label or "无法" in label) for label in screen):
            raise RuntimeError("No cancellation or unavailability feedback after returning")
    print(device.serial, "two cancelled/unavailable browser attempts preserved the guest profile")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
