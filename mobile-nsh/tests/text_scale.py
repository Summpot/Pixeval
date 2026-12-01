"""Check that Android's system text scale changes rendered type and preserves navigation."""
import argparse
import json
import re
import tempfile
import uuid
from contextlib import contextmanager
from itertools import combinations
from pathlib import Path
from zipfile import ZipFile

from chapter_turns import BOOK, Device, PACKAGE, open_epub, reveal, open_downloads
from navigation_language import LANGUAGES
from slider_geometry import audit_slider


@contextmanager
def opened_test_book(d):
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
        yield
    finally:
        d.shell("rm", "-f", remote)


def check_reader(d, scale, evidence=None):
    with opened_test_book(d):
        # The reported overflow included the wider, two-digit chapter counter.
        chapter = 11
        d.choose("打开小说目录")
        d.tap(reveal(d, f"第 {chapter} 页 · Chapter {chapter:02d}"))
        d.wait(f"目录 · {chapter} / 75")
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

        turn_to(chapter + 1, "下一页")
        selected = f"目录 · {chapter + 1} / 75"
        actions = ("上一页", "打开小说目录", "打开小说排版", "下一页")
        controls = d.wait(selected, *actions, "id:novel-toolbar")
        toolbar = controls["id:novel-toolbar"]
        width, height = d.input_size()
        boxes = {action: controls[action] for action in actions}
        assert 0 <= toolbar[0] < toolbar[2] <= width and 0 < toolbar[1] < toolbar[3] <= height, toolbar
        for label, (left, top, right, bottom) in boxes.items():
            assert right - left >= 44 and bottom - top >= 44, (scale, label, boxes)
            assert toolbar[0] <= left < right <= toolbar[2] and toolbar[1] <= top < bottom <= toolbar[3], (label, toolbar, boxes)
        for a, b in combinations(boxes.values(), 2):
            assert a[2] <= b[0] or b[2] <= a[0] or a[3] <= b[1] or b[3] <= a[1], (scale, a, b)
        # check_large_controls explicitly sets density to 160, so each pixel is 1 dp.
        bottom_gap = toolbar[3] - max(box[3] for box in boxes.values())
        body = controls.get("id:novel-page") or controls.get(f"第 {chapter + 1} 页正文")
        assert body and body[3] - body[1] >= height / 3 and body[3] <= toolbar[1], (scale, body, toolbar)
        if evidence:
            from mixed_flow import screen_image
            evidence.mkdir(parents=True, exist_ok=True)
            stem = evidence / f"{d.serial}-{scale}x"
            Path(str(stem) + ".xml").write_text(d.adb("exec-out", "cat", "/data/local/tmp/pixeval-chapter-window.xml"), encoding="utf-8")
            screen_image(d).save(str(stem) + ".png")
            report = {"serial":d.serial, "scale":scale, "viewport":[width,height], "toolbar":toolbar, "controls":boxes,
                      "webview":body, "last_control_bottom_gap_dp":bottom_gap}
            Path(str(stem) + ".json").write_text(json.dumps(report,ensure_ascii=False,indent=2), encoding="utf-8")
            print(json.dumps(report,ensure_ascii=False), flush=True)
        assert 2 <= bottom_gap <= 8, (scale, "toolbar bottom padding", bottom_gap, toolbar, boxes)
        d.choose("打开小说目录")
        d.wait(f"第 {chapter + 1} 页 · Chapter {chapter + 1:02d}")
        d.tap(reveal(d, f"第 {chapter} 页 · Chapter {chapter:02d}"))
        d.wait(f"目录 · {chapter} / 75")
        turn_to(chapter + 1, "下一页")
        d.wait(selected)
        d.choose("打开小说排版")
        for theme in ("system", "light", "sepia", "dark", "black"):
            reveal(d, "id:reader-theme-" + theme)
        if evidence:
            Path(str(stem) + "-themes.xml").write_text(d.adb("exec-out", "cat", "/data/local/tmp/pixeval-chapter-window.xml"), encoding="utf-8")
            screen_image(d).save(str(stem) + "-themes.png")
        for name in ("size", "height", "margin", "width"):
            audit_slider(d, "novel-range-" + name, evidence, f"{d.serial}-{scale}x-slider-{name}", "novel-value-" + name)
        d.tap(reveal(d, "选择正文字体"))
        d.tap(reveal(d, "内置 Noto Sans SC"))
        d.tap(reveal(d, "取消"))
        d.wait(selected)
        turn_to(chapter, "上一页")
        if navigation_errors:
            raise AssertionError(f"Contents navigation and type controls worked; missing toolbar actions: {navigation_errors}")
        print(d.serial, f"390x844 at {scale}x: both page turns, contents jump and font selection/cancel passed", flush=True)


def check_large_controls(d, activity, reader_only=False, evidence=None):
    def override(key):
        found = re.search(r"Override [^:]+:\s*(\S+)", d.shell("wm", key))
        return found[1] if found else "reset"

    size, density = override("size"), override("density")
    try:
        d.shell("wm", "density", "160")
        d.shell("wm", "size", "390x844")
        if reader_only:
            for scale in ("1.0", "2.0"):
                d.shell("settings", "put", "system", "font_scale", scale)
                check_reader(d, scale, evidence)
            return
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
        d.tap(reveal(d, "id:search-option-sort-date_asc"))
        d.choose("id:search-filter-apply")
        d.wait("搜索条件 · 1")
        d.choose("id:search-filter-trigger")
        d.choose("id:search-filter-reset")
        d.choose("id:search-filter-apply")
        d.wait("搜索条件")
        d.shell("input", "keyevent", "4")
        open_downloads(d)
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
        check_reader(d, "2.0", evidence)
    finally:
        d.shell("wm", "size", size)
        d.shell("wm", "density", density)


def check(d, large_controls=False, reader_only=False, evidence=None):
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated emulator")
    original = d.shell("settings", "get", "system", "font_scale")
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"
    ink = []
    try:
        if reader_only:
            check_large_controls(d, activity, reader_only=True, evidence=evidence)
            return
        for scale in ["1.0", "1.5"]:
            d.shell("settings", "put", "system", "font_scale", scale)
            d.shell("am", "start", "-S", "-W", "-n", activity)
            heading = "欢迎使用 Pixeval"
            screen = d.wait(heading, "更多")
            screenshot = d.screenshot()
            width, height = d.input_size()
            box = tuple(round(p * (screenshot.width/width if i % 2 == 0 else screenshot.height/height))
                        for i, p in enumerate(screen[heading]))
            image = screenshot.crop(box)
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
            check_large_controls(d, activity, evidence=evidence)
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
    mode.add_argument("--reader-controls", action="store_true", help="check the EPUB toolbar, contents and font picker at 1.0x and 2.0x")
    parser.add_argument("--evidence", type=Path, help="save the reader accessibility tree and screenshot for each tested scale")
    args = parser.parse_args()
    check(Device(args.serial), args.large_controls, args.reader_controls, args.evidence)
