"""Compare the bundled novel font against Android sans-serif and check a cold reopen."""
import argparse
import json
import time
import xml.etree.ElementTree as ET
from PIL import ImageChops, ImageStat
from chapter_turns import BOOK, Device, first_chapter, measure, navigation_alias, open_epub, reveal


def check(d, sample_turns=False):
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use a disposable emulator")
    d.adb("push", str(BOOK), "/sdcard/Download/" + BOOK.name)
    first_chapter(d)
    d.choose("打开小说排版")
    d.choose("选择正文字体")
    d.wait("衬线")
    root = ET.fromstring(d.adb("exec-out", "cat", "/data/local/tmp/pixeval-chapter-window.xml"))
    fonts = {"衬线", "无衬线", "系统字体", "内置 Noto Sans SC"}
    previous = next(navigation_alias(label) for node in root.iter("node")
                    if node.get("checked") == "true" or node.get("selected") == "true"
                    for child in node.iter("node") for label in [child.get("content-desc"), child.get("text")]
                    if label and navigation_alias(label) in fonts)
    d.choose(previous)
    d.choose("取消")

    def use(label):
        d.choose("打开小说排版")
        d.choose("选择正文字体")
        d.tap(reveal(d, label))
        d.tap(reveal(d, "应用"))
        d.wait("目录 · 1 / 75")

    def settled():
        end = time.monotonic() + 20
        last = None
        while time.monotonic() < end:
            screen = d.screen()
            if "未能载入内置字体，当前使用系统字体" in screen:
                raise RuntimeError("WebView could not load the packaged font")
            image = d.article()
            if last and image.tobytes() == last.tobytes() and ImageStat.Stat(image).stddev[0] > 10:
                return image
            last = image
        raise RuntimeError("Chapter text did not settle")

    try:
        use("无衬线")
        system = settled()
        use("内置 Noto Sans SC")
        bundled = settled()
        difference = ImageStat.Stat(ImageChops.difference(system, bundled)).mean[0]
        assert difference > 1, "The bundled font rendered identically to its system fallback"
        open_epub(d)
        restored = settled()
        mismatch = ImageStat.Stat(ImageChops.difference(restored, bundled)).mean[0]
        assert mismatch < 1, (difference, mismatch)
        print(d.serial, f"bundled font changed rendered pixels by {difference:.2f}/255; cold reopen differed by {mismatch:.2f}/255")
        if sample_turns:
            print(json.dumps(measure(d), ensure_ascii=False))
    finally:
        if sample_turns:
            first_chapter(d)
        use(previous)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--measure", action="store_true", help="measure 20 chapter actions with the bundled font")
    args = parser.parse_args()
    check(Device(args.serial), args.measure)
