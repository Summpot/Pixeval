"""Run the Pixiv search-to-details and search-to-login routes on a guest emulator."""
import argparse

from chapter_turns import Device, PACKAGE


def check(device):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an Android test emulator with a guest profile")
    device.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
    device.wait("本地作品流")
    width, height = device.screenshot().size
    for _ in range(6):
        screen = device.screen()
        if "搜索 Pixiv" in screen:
            device.tap(screen["搜索 Pixiv"])
            break
        device.shell("input", "swipe", str(width // 2), str(int(height * .8)),
                     str(width // 2), str(int(height * .25)), "350")
    else:
        raise RuntimeError("Search entry missing")
    screen = device.wait("登录以查看热门标签和联想")
    kind = next(label for label in screen if label.startswith("搜索类型 · "))
    device.choose(kind)
    device.choose("用户")
    device.choose("关键词或 ID")
    device.shell("input", "text", "9007199254740993")
    device.shell("input", "keyevent", "4")
    # Android 8 can publish a transient node location while the IME is
    # closing. Wait for the entry to stop moving before issuing the one tap.
    bounds = None
    for _ in range(8):
        current = device.wait("用户 ID 直达")["用户 ID 直达"]
        if current == bounds:
            device.tap(current)
            break
        bounds = current
    else:
        raise RuntimeError("The ID button did not settle after the IME closed")
    device.wait("ID · 9007199254740993", "登录以查看此条目")
    device.shell("input", "keyevent", "4")
    device.choose("搜索关键词")
    device.wait("9007199254740993", "登录以浏览作品")
    device.shell("input", "keyevent", "4")
    device.choose("管理 · 9007199254740993")
    device.choose("删除历史")
    print(device.serial, "user ID preserved all 16 digits; keyword search returned to editable history")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
