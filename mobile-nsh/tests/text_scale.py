"""Check that Android's system text scale changes rendered type and preserves navigation."""
import argparse
import re

from chapter_turns import Device, PACKAGE, reveal
from navigation_language import LANGUAGES


def check_large_controls(d, activity):
    def override(key):
        found = re.search(r"Override [^:]+:\s*(\S+)", d.shell("wm", key))
        return found[1] if found else "reset"

    size, density = override("size"), override("density")
    try:
        d.shell("wm", "density", "160")
        d.shell("wm", "size", "390x844")
        d.shell("settings", "put", "system", "font_scale", "2.0")
        d.shell("am", "start", "-S", "-W", "-n", activity)
        d.tap(reveal(d, "导航 · 搜索"))
        previous = None
        for _ in range(12):
            panel = d.wait("搜索条件", "登录以查看热门标签和联想")["搜索条件"]
            if previous == panel:
                d.tap(panel)
                break
            previous = panel
        else:
            raise AssertionError("Search filter button did not settle after opening Search")
        d.wait("收起搜索条件")
        d.tap(reveal(d, "排序 · 最新"))
        d.choose("最早")
        d.wait("排序 · 最早")
        d.shell("input", "swipe", "195", "698", "195", "180", "480")
        d.tap(reveal(d, "重置搜索条件"))
        d.shell("input", "swipe", "195", "180", "195", "698", "480")
        reveal(d, "排序 · 最新")
        d.shell("input", "keyevent", "4")
        d.tap(reveal(d, "普通下载"))
        d.tap(reveal(d, "下载设置"))
        reveal(d, "下载路径宏")
        d.shell("input", "keyevent", "4")
        d.wait("下载设置")
        d.shell("input", "keyevent", "4")
        d.tap(reveal(d, "更多"))
        d.tap(reveal(d, "导航 · 设置"))
        d.tap(reveal(d, "自定义导航"))
        d.tap(reveal(d, "编排 · 推荐"))
        reveal(d, "下移")
        d.shell("input", "keyevent", "4")
        d.wait("编排 · 推荐")
        d.shell("input", "keyevent", "4")
        d.tap(reveal(d, "使用帮助"))
        reveal(d, *LANGUAGES, *(labels[0] for labels in LANGUAGES.values()))
        print(d.serial, "390x844 at 2.0x: search sort/reset, queue settings, navigation editor and help", flush=True)
    finally:
        d.shell("wm", "size", size)
        d.shell("wm", "density", density)


def check(d, large_controls=False):
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated emulator")
    original = d.shell("settings", "get", "system", "font_scale")
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"
    ink = []
    try:
        for scale in ["1.0", "1.5"]:
            d.shell("settings", "put", "system", "font_scale", scale)
            d.shell("am", "start", "-S", "-W", "-n", activity)
            heading = "阅读已下载的作品"
            screen = d.wait(heading, "更多")
            image = d.screenshot().crop(screen[heading])
            background = image.getpixel((0, 0))
            mask = image.point(lambda p: 255 if abs(p - background) > 48 else 0)
            bounds = mask.getbbox()
            if bounds is None:
                raise AssertionError(("missing heading ink", screen[heading]))
            ink.append(bounds[3] - bounds[1])
            d.choose("更多")
            d.tap(reveal(d, "导航 · 设置"))
            d.tap(reveal(d, "API 请求设置"))
            reveal(d, "图片镜像主机")
            d.shell("input", "keyevent", "4")
            d.wait("API 请求设置", "设置迁移")
        print(d.serial, "heading ink heights", ink, "at 1.0x/1.5x", flush=True)
        assert ink[1] >= ink[0] * 1.2, ink
        if large_controls:
            check_large_controls(d, activity)
    finally:
        if original in ["", "null"]:
            d.shell("settings", "delete", "system", "font_scale")
        else:
            d.shell("settings", "put", "system", "font_scale", original)
        d.shell("am", "force-stop", PACKAGE)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--large-controls", action="store_true", help="also exercise search, queue, editor and help on a narrow screen at 2.0x")
    args = parser.parse_args()
    check(Device(args.serial), args.large_controls)
