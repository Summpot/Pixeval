"""Reorder default home cards with a real touch drag and verify persistence on a test emulator."""
import argparse
import json
from pathlib import Path
from chapter_turns import Device, PACKAGE
from navigation import editor_snapshot, reveal


def run(device):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated Android emulator")
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"
    device.shell("am", "start", "-S", "-W", "-n", activity)
    device.choose("id:home-edit")
    first, second = "编排 · 特辑", "编排 · 推荐画师"
    screen = device.wait(first, second, "id:home-reorder-0")
    if screen[first][1] >= screen[second][1]:
        raise RuntimeError("Use the default test card layout")
    editor_snapshot(device, "home-original", "home-reorder-0", "home-reorder-1")
    left, top, right, bottom = screen["id:home-reorder-0"]
    x, y = (left + right) // 2, (top + bottom) // 2
    device.shell("input", "swipe", str(x), str(y), str(x), str(y + screen[second][1] - screen[first][1]), "440")
    screen = device.wait(first, second)
    assert screen[second][1] < screen[first][1], screen
    editor_snapshot(device, "home-moved", "home-reorder-0", "home-reorder-1")
    recommended = "编排 · 推荐作品"
    def parameters():
        device.tap(reveal(device, recommended))
        device.tap(reveal(device, "编辑参数"))
    locales = Path(__file__).resolve().parents[1] / "locales"
    work = json.loads((locales / "home.json").read_text(encoding="utf-8"))["home.WorkType"]
    kinds = json.loads((locales / "subscriptions.json").read_text(encoding="utf-8"))
    def work_type(kind):
        return reveal(device, *(f"{label} · {kinds[kind][lang]}" for lang, label in work.items()))
    parameters()
    device.tap(work_type("subscriptions.Art"))
    device.tap(reveal(device, "小说"))
    device.tap(reveal(device, "完成参数编辑"))
    device.tap(reveal(device, "保存首页卡片"))
    device.wait("首页卡片已保存")
    device.shell("am", "start", "-S", "-W", "-n", activity)
    device.choose("id:home-edit")
    device.tap(reveal(device, "id:home-layout-preview"))
    screen = device.wait("推荐画师", "特辑")
    assert screen["推荐画师"][1] < screen["特辑"][1], screen
    device.tap(reveal(device, "id:home-all-0"))
    device.wait("登录以浏览作品")
    device.shell("am", "start", "-S", "-W", "-n", activity)
    device.choose("id:home-edit")
    parameters()
    work_type("subscriptions.Novels")
    device.tap(reveal(device, "还原默认卡片"))
    device.tap(reveal(device, "保存首页卡片"))
    device.wait("首页卡片已保存")
    print(device.serial, "verified card order and work type after restart, opened the feed and restored defaults")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    run(Device(parser.parse_args().serial))
