"""Check that Android's system text scale changes rendered type and preserves navigation."""
import argparse
import re
import tempfile
import uuid
from pathlib import Path
from zipfile import ZipFile

from chapter_turns import BOOK, Device, PACKAGE, open_epub, reveal
from navigation_language import LANGUAGES


def large_reader(d):
    name = "Pixeval-Type-" + uuid.uuid4().hex[:12] + ".epub"
    remote = "/sdcard/Download/" + name
    # The reader keys progress by content. Give this copy its own identity.
    with tempfile.TemporaryDirectory() as folder:
        fixture = Path(folder) / name
        fixture.write_bytes(BOOK.read_bytes())
        with ZipFile(fixture, "a") as epub:
            epub.comment = name.encode()
        d.adb("push", str(fixture), remote)
    try:
        open_epub(d, name)
        screen = d.wait("打开小说目录")
        chapter = next(int(m[1]) for label in screen if (m := re.fullmatch(r"目录 · (\d+) / 75", label)))
        step = 1 if chapter < 75 else -1
        navigation_errors = []
        def turn_to(target, label):
            screen = d.wait("打开小说目录")
            if label in screen:
                d.tap(screen[label])
            else:
                navigation_errors.append(label)
                print(d.serial, "EPUB toolbar action unavailable:", label, flush=True)
                d.tap(screen["打开小说目录"])
                d.tap(reveal(d, f"第 {target} 页 · Chapter {target:02d}"))
            d.wait(f"目录 · {target} / 75")

        turn_to(chapter + step, "下一页" if step == 1 else "上一页")
        selected = f"目录 · {chapter + step} / 75"
        d.wait(selected)
        d.choose("打开小说目录")
        d.wait(f"第 {chapter + step} 页 · Chapter {chapter + step:02d}")
        d.shell("input", "keyevent", "4")
        d.wait(selected)
        d.choose("打开小说排版")
        d.tap(reveal(d, "选择正文字体"))
        d.tap(reveal(d, "内置 Noto Sans SC"))
        d.tap(reveal(d, "取消"))
        d.wait(selected)
        turn_to(chapter, "上一页" if step == 1 else "下一页")
        if navigation_errors:
            raise AssertionError(f"Contents navigation and type controls worked; missing toolbar actions: {navigation_errors}")
        print(d.serial, "390x844 at 2.0x: EPUB page turn, contents and type controls passed", flush=True)
    finally:
        d.shell("rm", "-f", remote)


def check_large_controls(d, activity, reader_only=False):
    def override(key):
        found = re.search(r"Override [^:]+:\s*(\S+)", d.shell("wm", key))
        return found[1] if found else "reset"

    size, density = override("size"), override("density")
    try:
        d.shell("wm", "density", "160")
        d.shell("wm", "size", "390x844")
        d.shell("settings", "put", "system", "font_scale", "2.0")
        if reader_only:
            large_reader(d)
            return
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
        large_reader(d)
    finally:
        d.shell("wm", "size", size)
        d.shell("wm", "density", density)


def check(d, large_controls=False, reader_only=False):
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated emulator")
    original = d.shell("settings", "get", "system", "font_scale")
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"
    ink = []
    try:
        if reader_only:
            check_large_controls(d, activity, reader_only=True)
            return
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
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--large-controls", action="store_true", help="exercise search, queue, editor, help and EPUB controls on a narrow screen at 2.0x")
    mode.add_argument("--reader-controls", action="store_true", help="check only the 2.0x EPUB toolbar, contents and font picker")
    args = parser.parse_args()
    check(Device(args.serial), args.large_controls, args.reader_controls)
