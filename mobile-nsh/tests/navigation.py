"""Exercise native navigation editing on an isolated emulator using the default layout."""
import argparse
from chapter_turns import Device, PACKAGE


def reveal(device, *labels):
    width, height = device.screenshot().size
    for _ in range(10):
        screen = device.screen()
        for label in labels:
            if label in screen:
                return screen[label]
        device.shell("input", "swipe", str(width // 2), str(height * 3 // 4),
                     str(width // 2), str(height // 3), "300")
    raise RuntimeError(f"Missing {labels} in {list(screen)}")


def run(device):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated Android emulator")
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"
    device.shell("am", "start", "-S", "-W", "-n", activity)
    device.wait("导航 · 搜索", "更多")
    device.choose("更多")
    device.tap(reveal(device, "自定义导航"))
    device.tap(reveal(device, "编排 · 搜索", "搜索"))
    device.choose("移入更多")
    device.tap(reveal(device, "保存导航"))
    device.wait("导航已保存")
    device.shell("am", "start", "-S", "-W", "-n", activity)
    screen = device.wait("更多", "导航 · 推荐")
    assert "导航 · 搜索" not in screen, screen
    device.choose("更多")
    device.tap(reveal(device, "导航 · 搜索"))
    device.wait("搜索关键词")
    device.shell("input", "keyevent", "4")
    device.tap(reveal(device, "自定义导航"))
    device.tap(reveal(device, "还原默认布局"))
    device.tap(reveal(device, "保存导航"))
    device.wait("导航已保存")
    device.shell("am", "start", "-S", "-W", "-n", activity)
    device.wait("更多", "导航 · 搜索")
    print(device.serial, "moved search to overflow, reopened it after restart and restored the default bar")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    run(Device(parser.parse_args().serial))
