"""Export the same 75-chapter novel through the Android system picker in four formats."""
import argparse
import re
import subprocess
import tempfile
import time
import uuid
import zipfile
import xml.etree.ElementTree as ET
from pathlib import Path

from chapter_turns import BOOK, Device, PACKAGE, reveal


def downloads(d):
    screen = d.wait("Show roots")
    drawer_open = "Open from" in screen or "Save to" in screen
    if "Downloads" in screen and not drawer_open:
        return
    if not drawer_open:
        d.tap(screen["Show roots"])
    end = time.monotonic() + 20
    while time.monotonic() < end:
        screen = d.screen()
        if "Downloads" not in screen:
            continue
        root = ET.fromstring(d.adb("exec-out", "cat", "/data/local/tmp/pixeval-chapter-window.xml"))
        for tree in root.iter("node"):
            if tree.get("resource-id", "").endswith("/roots_list"):
                for node in tree.iter("node"):
                    if node.get("text") == "Downloads":
                        d.tap(tuple(map(int, re.findall(r"\d+", node.get("bounds", "")))))
                        return
        if "Recent" in screen:
            d.tap(screen["Downloads"])
            return
    raise RuntimeError("Downloads was missing from the system drawer")


def check(d, link_only=False, render=False):
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated emulator")
    title = "nsh-book-" + uuid.uuid4().hex[:12]
    folder = "/sdcard/Download/"
    name = title + ".epub"
    owned = [name]
    with tempfile.TemporaryDirectory() as tmp:
        file = Path(tmp) / name
        with zipfile.ZipFile(BOOK) as source, zipfile.ZipFile(file, "w") as book:
            for entry in source.infolist():
                data = source.read(entry)
                if entry.filename.endswith(".opf"):
                    data, count = re.subn(b"<dc:title>[^<]*</dc:title>", f"<dc:title>{title}</dc:title>".encode(), data)
                    assert count == 1
                if entry.filename == "OEBPS/page_0.xhtml":
                    link = f'<p><a href="https://example.invalid/{title}">阅读外部网页</a></p>'.encode()
                    data = data.replace(b"<body>", b"<body>"+link)
                book.writestr(entry, data)
        original = file.read_bytes()
        d.adb("push", str(file), folder + name)
    try:
        d.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
        d.tap(reveal(d, "选择小说文件"))
        downloads(d)
        d.tap(reveal(d, name))
        if link_only:
            d.choose("阅读外部网页")
            handler = d.shell("cmd", "package", "resolve-activity", "--brief", "-a",
                              "android.intent.action.VIEW", "-d", f"https://example.invalid/{title}").splitlines()[-1]
            expected = handler.partition("/")[0]
            end = time.monotonic() + 25
            previous = None
            while time.monotonic() < end:
                state = d.shell("dumpsys", "window")
                focus = next((line.strip() for line in state.splitlines() if "mCurrentFocus=" in line), "")
                # Chrome dispatches through a transient activity on Android 17.
                if expected + "/" in focus and focus == previous and "IntentDispatcher" not in focus:
                    break
                previous = focus
                time.sleep(.75)
            else:
                raise RuntimeError(f"No stable window for {handler}; last focus {previous}")
            d.shell("input", "keyevent", "4")
            d.wait("阅读外部网页", "打开小说目录")
            print(d.serial, "user-selected HTTPS link opened outside the reader and Back restored the chapter")
            return
        d.choose("打开小说目录")
        d.choose("导出小说")
        for label, ext in [("EPUB", "epub"), ("HTML", "html"), ("Markdown", "md"), ("TXT", "txt")]:
            d.choose(label)
            d.choose("另存到文件")
            d.wait("SAVE", "Show roots")
            downloads(d)
            output = f"Pixeval-{title}.{ext}"
            owned.append(output)
            # Android 8 animates the filename keyboard as the drawer closes.
            # A tap at the old SAVE bounds hits the keyboard instead.
            end = time.monotonic() + 30
            previous = None
            while time.monotonic() < end:
                screen = d.screen()
                bounds = screen.get("SAVE") if output in screen else None
                if bounds and bounds == previous:
                    d.tap(bounds)
                    break
                previous = bounds
            else:
                raise RuntimeError(f"Unstable system save picker for {output}: {list(screen)}")
            d.wait("已保存到所选位置")
            payload = subprocess.check_output(["adb", "-s", d.serial, "exec-out", "cat", folder+output], timeout=30)
            if ext == "epub":
                assert payload == original
            else:
                text = payload.decode("utf-8")
                assert text.index("Body 1 paragraph 1") < text.index("Body 75 paragraph 32")
                assert "夜明けの空" in text and "<script" not in text
                if ext == "html":
                    assert '<section id="chapter-75">' in text and "<h2>Chapter 01</h2>" in text
                if ext == "md":
                    assert "## Chapter 01" in text and '<a id="chapter-75"></a>' in text
                if ext in ("html", "md"):
                    assert f"https://example.invalid/{title}" in text
            if render and ext in ("epub", "html"):
                import pymupdf
                with pymupdf.open(stream=payload, filetype=ext) as external:
                    external.layout(width=480, height=740, fontsize=14)
                    body = " ".join(" ".join(page.get_text().split()) for page in external)
                    assert body.index("Body 1 paragraph 1") < body.index("Body 75 paragraph 32")
                    for page in (external[0], external[-1]):
                        pixels = page.get_pixmap(colorspace=pymupdf.csGRAY).samples
                        assert min(pixels) < max(pixels)
                    print(d.serial, label, len(external), "MuPDF pages; first and last chapters rendered", flush=True)
            print(d.serial, label, len(payload), "bytes verified", flush=True)
        d.choose("返回目录")
        d.choose("关闭")
        d.wait("打开小说目录")
    finally:
        for filename in owned:
            d.shell("rm", "-f", folder + filename)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--link", action="store_true", help="follow one HTTPS link and return without signing in")
    parser.add_argument("--render", action="store_true", help="also render exported EPUB and HTML with PyMuPDF")
    args = parser.parse_args()
    check(Device(args.serial), args.link, args.render)
