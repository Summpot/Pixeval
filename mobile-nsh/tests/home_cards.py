"""Reorder default home cards with a real touch drag and verify persistence on a test emulator."""
import argparse
from chapter_turns import Device, PACKAGE
from navigation import reveal


def run(device):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated Android emulator")
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"
    device.shell("am", "start", "-S", "-W", "-n", activity)
    device.choose("首页卡片")
    device.choose("编辑首页卡片")
    first, second = "编排 · 特辑", "编排 · 推荐画师"
    screen = device.wait(first, second, "拖动排序")
    if screen[first][1] >= screen[second][1]:
        raise RuntimeError("Use the default test card layout")
    left, top, right, bottom = screen["拖动排序"]
    x, y = (left + right) // 2, (top + bottom) // 2
    device.shell("input", "swipe", str(x), str(y), str(x), str(y + screen[second][1] - screen[first][1]), "440")
    screen = device.wait(first, second)
    assert screen[second][1] < screen[first][1], screen
    device.tap(reveal(device, "保存首页卡片"))
    device.wait("首页卡片已保存")
    device.shell("am", "start", "-S", "-W", "-n", activity)
    device.choose("首页卡片")
    screen = device.wait("推荐画师", "特辑")
    assert screen["推荐画师"][1] < screen["特辑"][1], screen
    device.choose("推荐画师")
    device.wait("登录以浏览作品")
    device.shell("input", "keyevent", "4")
    device.choose("编辑首页卡片")
    device.tap(reveal(device, "还原默认卡片"))
    device.tap(reveal(device, "保存首页卡片"))
    device.wait("首页卡片已保存")
    print(device.serial, "touch-dragged a home card, verified order after restart, opened its feed and restored defaults")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    run(Device(parser.parse_args().serial))
