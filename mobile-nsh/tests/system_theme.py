"""Compare the rendered navigation color with Android's resources in light and dark mode."""
import argparse
from collections import Counter
import io
import re
import subprocess
import time
import xml.etree.ElementTree as ET

from PIL import Image
from chapter_turns import Device, PACKAGE, open_search


def check(d):
    assert d.serial.startswith("emulator-") and d.shell("getprop", "ro.kernel.qemu") == "1"
    original = d.shell("cmd", "uimode", "night").split(":")[-1].strip()
    assert original in {"no", "yes", "auto"}, original
    dynamic = int(d.shell("getprop", "ro.build.version.sdk")) >= 31
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"
    try:
        for mode, tone in [("no", 600), ("yes", 200), ("no", 600)]:
            d.shell("cmd", "uimode", "night", mode)
            d.shell("am", "start", "-W", "-n", activity)
            open_search(d)
            expected = None
            if dynamic:
                result = d.shell("cmd", "overlay", "lookup", "android", f"android:color/system_accent1_{tone}")
                match = re.search(r"#ff([0-9a-fA-F]{6})\b", result)
                assert match, result
                expected = tuple(bytes.fromhex(match[1]))
            deadline = time.monotonic() + 35
            while True:
                bounds = d.wait("导航 · 搜索")["导航 · 搜索"]
                root = ET.fromstring(d.adb("exec-out", "cat", "/data/local/tmp/pixeval-chapter-window.xml"))
                selected = any(node.get("package") == d.package and node.get("resource-id") == "nav-tab-Search"
                               and node.get("selected") == "true" for node in root.iter("node"))
                data = subprocess.check_output(["adb", "-s", d.serial, "exec-out", "screencap", "-p"], timeout=30)
                image = Image.open(io.BytesIO(data)).convert("RGB")
                width, height = d.input_size()
                rect = tuple(round(p * (image.width / width if i % 2 == 0 else image.height / height))
                             for i, p in enumerate(bounds))
                region = image.crop(rect)
                counts = Counter({rgb: n for n, rgb in region.getcolors(region.width * region.height)})
                background = counts.most_common(1)[0][0]
                correct_bg = max(background) < 110 if mode == "yes" else min(background) > 160
                if expected:
                    ink = sum(n for rgb, n in counts.items() if max(abs(a-b) for a,b in zip(rgb, expected)) <= 3)
                else:
                    ink = sum(n for rgb, n in counts.items() if abs(sum(rgb) - sum(background)) > 300)
                if selected and correct_bg and ink >= 8:
                    break
                assert time.monotonic() < deadline, (mode, selected, expected, ink, counts.most_common(8))
            print(d.serial, mode, "background", background, "accent", expected, "matching text pixels", ink, flush=True)
    finally:
        d.shell("cmd", "uimode", "night", original)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
