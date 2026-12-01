"""Exercise native navigation editing on an isolated emulator using the default layout."""
import argparse
import os
import re
from pathlib import Path
from chapter_turns import Device, PACKAGE, reveal


def editor_snapshot(device, name, *handles):
    directory = os.environ.get("PIXEVAL_UI_EVIDENCE")
    if not directory:
        return
    from navigation_shell import bounds, snapshot
    nodes, _ = snapshot(device, Path(directory), name, ids=handles)
    densities = re.findall(r"(?:Physical|Override) density:\s*(\d+)", device.shell("wm", "density"))
    dpi = int(densities[-1])
    for handle in handles:
        x1, y1, x2, y2 = bounds(nodes[handle])
        assert min(x2 - x1, y2 - y1) * 160 >= 44 * dpi, (name, handle, dpi, (x1, y1, x2, y2))


def run(device):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated Android emulator")
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"
    device.shell("am", "start", "-S", "-W", "-n", activity)
    device.wait("导航 · 搜索", "更多")
    device.choose("id:nav-tab-More")
    device.tap(reveal(device, "自定义导航"))
    # Drag moves within this draft. Moving the same handle back must restore the original order.
    first, second = "id:navigation-reorder-WorkRecommended", "id:navigation-reorder-Search"
    positions = device.wait(first, second)
    before = positions[first][1] < positions[second][1]
    editor_snapshot(device, "navigation-original", first[3:], second[3:])
    for expected in (not before, before):
        left, top, right, bottom = positions[first]
        x, y = (left + right) // 2, (top + bottom) // 2
        other_top, other_bottom = positions[second][1], positions[second][3]
        device.shell("input", "swipe", str(x), str(y), str(x), str((other_top + other_bottom) // 2), "440")
        positions = device.wait(first, second)
        assert (positions[first][1] < positions[second][1]) == expected, positions
        editor_snapshot(device, "navigation-restored" if expected == before else "navigation-moved", first[3:], second[3:])
    device.tap(reveal(device, "编排 · 搜索", "搜索"))
    device.choose("移入更多")
    device.tap(reveal(device, "保存导航"))
    device.wait("导航已保存")
    device.shell("am", "start", "-S", "-W", "-n", activity)
    screen = device.wait("更多", "导航 · 推荐")
    assert "导航 · 搜索" not in screen and "id:nav-tab-Search" not in screen, screen
    device.choose("id:nav-tab-More")
    device.tap(reveal(device, "导航 · 搜索"))
    device.wait("搜索关键词")
    device.shell("input", "keyevent", "4")
    device.tap(reveal(device, "自定义导航"))
    device.tap(reveal(device, "还原默认布局"))
    device.tap(reveal(device, "保存导航"))
    device.wait("导航已保存")
    device.shell("am", "start", "-S", "-W", "-n", activity)
    device.wait("更多", "导航 · 搜索", "id:nav-tab-Search")
    print(device.serial, "moved search to overflow, reopened it after restart and restored the default bar")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    run(Device(parser.parse_args().serial))
