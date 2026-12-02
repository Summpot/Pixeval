"""Measure 20 contents interactions on an unlocked, portrait Android test emulator.

Install the build under test first. Run with Python 3, Pillow and adb on PATH:
    python mobile-nsh/tests/chapter_turns.py emulator-5582
The fixture is a 75-chapter Pixeval export with 32 numbered paragraphs per chapter.
"""

import argparse
import csv
import hashlib
import io
import json
import math
import os
from pathlib import Path
import re
import subprocess
import sys
import time
import uuid
import xml.etree.ElementTree as ET
from PIL import Image, ImageChops, ImageStat


PACKAGE = os.environ.get("PIXEVAL_ANDROID_PACKAGE", "io.github.pixeval.nativeshell")
if PACKAGE not in {"io.github.pixeval.nativeshell", "io.github.pixeval.tests.uicandidate"}:
    raise ValueError("PIXEVAL_ANDROID_PACKAGE must identify the product or its isolated UI candidate")
BOOK = Path(__file__).parent / "fixtures" / "Pixeval-Chapters-75.epub"


# Keep the interaction fixtures language-independent while retaining every real
# accessibility label. Only nodes owned by Pixeval receive these aliases.
def navigation_aliases():
    keys = {}
    for source in sorted((Path(__file__).resolve().parents[1] / "locales").glob("*.json")):
        keys.update(json.loads(source.read_text(encoding="utf-8")))
    plain, formats = {}, []
    for translations in keys.values():
        if not isinstance(translations, dict):
            continue
        for value in translations.values():
            variables = re.split(r"(%\{\w+\})", value)
            # Bare pairs are ambiguous outside their original component. Translate
            # their individual labels below instead of treating every pair as a queue row.
            if len(variables) == 5 and variables[::2] == ["", " · ", ""]:
                continue
            if len(variables) > 1:
                regex = "".join("(?P<" + part[2:-1] + ">.+?)" if i % 2 else re.escape(part)
                                for i, part in enumerate(variables))
                formats.append((sum(len(s) for s in variables[::2]), re.compile(regex), translations["zh"]))
            else:
                plain[value] = translations["zh"]
                # Android's native alert buttons capitalize their visible labels.
                plain[value.upper()] = translations["zh"]
    # Prefer "Folder · … (grant access again)" to the shorter "Folder · …".
    formats.sort(key=lambda item: item[0], reverse=True)
    return plain, [(expression, template) for _, expression, template in formats]


_NAV_LABELS, _NAV_FORMATS = navigation_aliases()


def navigation_alias(value):
    if value in _NAV_LABELS:
        return _NAV_LABELS[value]
    for expression, template in _NAV_FORMATS:
        match = expression.fullmatch(value)
        if match:
            for name, argument in match.groupdict().items():
                template = template.replace("%{" + name + "}", _NAV_LABELS.get(argument, argument))
            return template
    if " · " in value:
        return " · ".join(_NAV_LABELS.get(part, part) for part in value.split(" · "))
    return value


def daemon_unreachable(proc):
    message = proc.stderr.lower()
    if "failed to start daemon" in message and "cannot connect to daemon" in message:
        return True
    # Windows ADB also reports a loopback connect timeout before dispatch.
    # A timeout after dispatch cannot establish whether an input was delivered.
    return proc.returncode == 1 and not proc.stdout and re.fullmatch(
        r"\* daemon still not running\r?\n(?:error|adb\.exe): cannot connect to daemon at tcp:5037: "
        r"cannot connect to 127\.0\.0\.1:5037: [^\r\n]+ \(10060\)", message.strip()
    ) is not None


class Device:
    def __init__(self, serial, package=PACKAGE):
        self.serial = serial
        self.package = package
        self.data_root = f"/data/user/0/{package}/files/nsh/{package}"

    def adb(self, *args):
        command = ["adb", "-s", self.serial, *args]
        for attempt in range(3):
            proc = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, encoding="utf-8", timeout=45)
            if proc.returncode == 0:
                return proc.stdout.strip()
            # This Windows client error occurs before any transport reaches Android.
            before_transport = daemon_unreachable(proc)
            # Some clients returned 255 with no reply even for getprop. Only
            # these exact observations can be repeated after ambiguous delivery.
            reads = {
                ("shell", "getprop", "ro.kernel.qemu"), ("shell", "getprop", "ro.build.version.sdk"),
                ("shell", "getprop", "ro.product.cpu.abi"), ("shell", "id", "-u"),
                ("shell", "wm", "size"), ("shell", "wm", "density"), ("shell", "dumpsys", "display"),
                ("shell", "dumpsys", "window", "displays"), ("shell", "dumpsys", "accessibility"),
                ("shell", "pm", "path", self.package), ("shell", "dumpsys", "package", self.package),
                ("shell", "dumpsys", "meminfo", self.package), ("shell", "dumpsys", "gfxinfo", self.package, "framestats"),
                ("shell", "stat", "-c", "%u", "/data/user/0/" + self.package),
            }
            firewall_read = (len(args) >= 6 and args[0] == "shell" and args[1] in {"iptables", "ip6tables"}
                             and args[2:4] == ("-w", "5") and (args[4:] == ("-S", "OUTPUT") or
                             (len(args) == 12 and args[4:9] == ("-C", "OUTPUT", "-m", "owner", "--uid-owner")
                              and args[9].isdigit() and args[10:] == ("-j", "REJECT"))))
            unanswered_read = (proc.returncode == 255 and not proc.stdout and not proc.stderr
                               and (args in reads or firewall_read))
            if not (before_transport or unanswered_read) or attempt == 2:
                sys.stderr.write(proc.stderr)
                proc.check_returncode()
            reason = "daemon unavailable before dispatch" if before_transport else "read-only query returned 255 without a reply"
            print(f"{self.serial}: {reason}, retry {attempt + 1}/2", file=sys.stderr, flush=True)
            time.sleep(1 + attempt)

    def shell(self, *args):
        return self.adb("shell", *args)

    def screen(self):
        path = "/data/local/tmp/pixeval-chapter-window.xml"
        try:
            if "dumped to" not in self.shell("uiautomator", "dump", path):
                return {}
            root = ET.fromstring(self.adb("exec-out", "cat", path))
        except (subprocess.CalledProcessError, subprocess.TimeoutExpired, ET.ParseError):
            # The accessibility root and the adb connection can disappear
            # during recreation. wait() retries this read, never the input.
            return {}
        labels = {}
        for node in root.iter("node"):
            bounds = tuple(map(int, re.findall(r"-?\d+", node.get("bounds", ""))))
            if len(bounds) == 4 and bounds[2] > bounds[0] and bounds[3] > bounds[1]:
                resource = node.get("resource-id")
                if resource and node.get("package") == self.package:
                    labels.setdefault("id:" + resource, bounds)
                for label in (node.get("content-desc"), node.get("text")):
                    if label:
                        labels.setdefault(label, bounds)
                        if node.get("package") == self.package:
                            labels.setdefault(navigation_alias(label), bounds)
        return labels

    def raw_labels(self):
        if not self.screen():
            return set()
        root = ET.fromstring(self.adb("exec-out", "cat", "/data/local/tmp/pixeval-chapter-window.xml"))
        return {label for node in root.iter("node") if node.get("package") == self.package
                for label in (node.get("text"), node.get("content-desc")) if label}

    def wait(self, *labels):
        deadline = time.monotonic() + 35
        while time.monotonic() < deadline:
            screen = self.screen()
            if all(label in screen for label in labels):
                return screen
        raise RuntimeError(f"Missing {labels}; visible labels: {list(screen)[:35]}")

    def tap(self, bounds):
        x, y, right, bottom = bounds
        self.shell("input", "tap", str((x + right) // 2), str((y + bottom) // 2))

    def choose(self, label):
        self.tap(self.wait(label)[label])

    def screenshot(self):
        data = subprocess.check_output(["adb", "-s", self.serial, "exec-out", "screencap", "-p"], timeout=30)
        return Image.open(io.BytesIO(data)).convert("L")

    def input_size(self):
        # Android 8 can capture physical pixels while input uses an overridden logical size.
        current = re.search(r"\bcur=(\d+)x(\d+)", self.shell("dumpsys", "window", "displays"))
        return tuple(map(int, current.groups())) if current else self.screenshot().size

    def article(self):
        image = self.screenshot()
        # Omit native chrome, including the footer's changing page number.
        return image.crop((20, int(image.height * .17), image.width - 20, int(image.height * .6)))


def frames(output, stages=None):
    header = None
    for row in csv.reader(output.splitlines()):
        if row and row[0] == "Flags":
            header = row
        elif header and row and row[0] == "0":
            values = dict(zip(header, row))
            start = int(values["IntendedVsync"])
            end = int(values["FrameCompleted"])
            if 0 < end - start < 5_000_000_000:
                deadline = int(values.get("FrameDeadline", 0))
                if stages is not None:
                    sample = {}
                    for label, a, b in (
                        ("vsync_delay", "IntendedVsync", "Vsync"),
                        ("layout", "PerformTraversalsStart", "DrawStart"),
                        ("draw_recording", "DrawStart", "SyncQueued"),
                        ("render_queue", "SyncQueued", "SyncStart"),
                        ("issue_commands", "IssueDrawCommandsStart", "SwapBuffers"),
                        ("after_swap", "SwapBuffers", "FrameCompleted"),
                    ):
                        begin, finish = int(values.get(a, 0)), int(values.get(b, 0))
                        if start <= begin <= finish <= end:
                            sample[label] = (finish - begin) / 1e6
                    stages[start, end] = sample
                yield (start, end), ((end - start) / 1e6, end > deadline if deadline else None)


def reveal(device, *labels):
    width, height = device.input_size()
    # The picker button can be above a restored scroll position, or appear
    # while the home cards are loading. Search both directions using short swipes.
    for begin, end in ((.72, .45), (.45, .72)):
        previous = None
        for _ in range(15):
            screen = device.screen()
            for label in labels:
                if label in screen:
                    return screen[label]
            if not screen:
                continue
            if screen == previous:
                break
            previous = screen
            device.shell("input", "swipe", str(width // 2), str(int(height * begin)),
                         str(width // 2), str(int(height * end)), "330")
    raise RuntimeError(f"Missing {labels} in {list(screen)}")


def open_downloads(device):
    device.choose("导航 · 下载")


def open_more(device):
    device.choose("更多")


def open_settings(device):
    open_more(device)
    device.tap(reveal(device, "导航 · 设置"))


def open_discovery(device):
    device.choose("导航 · 推荐")


def open_search(device):
    device.choose("导航 · 搜索")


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


def choose_download_document(device, name):
    # DocumentsUI on newer Android may expose the row as "name, size, date".
    # Match the filename in the result list only, never the search text or a
    # "Preview the file" action for that same document.
    def result():
        labels = device.screen()
        if not labels:
            return None, labels
        root = ET.fromstring(device.adb("exec-out", "cat", "/data/local/tmp/pixeval-chapter-window.xml"))
        for listing in root.iter("node"):
            is_list = listing.get("class", "").endswith(("RecyclerView", "ListView", "GridView"))
            if not is_list and listing.get("resource-id", "").rsplit("/", 1)[-1] not in {"dir_list", "container_directory"}:
                continue
            for node in listing.iter("node"):
                if node.get("package") not in {"com.android.documentsui", "com.google.android.documentsui"}:
                    continue
                values = [node.get("text", ""), node.get("content-desc", "")]
                if any(v == name or v.startswith(name + ",") for v in values):
                    bounds = tuple(map(int, re.findall(r"-?\d+", node.get("bounds", ""))))
                    if len(bounds) == 4 and bounds[2] > bounds[0] and bounds[3] > bounds[1]:
                        return bounds, labels
        return None, labels

    bounds, labels = result()
    if bounds:
        device.tap(bounds)
        return
    # All callers create ASCII fixture basenames. Use the system search so
    # directory size, sort order and prior unrelated downloads cannot hide it.
    if not re.fullmatch(r"[A-Za-z0-9_.-]+", name):
        raise ValueError(f"Unsupported fixture basename: {name}")
    device.choose("Search")
    end = time.monotonic() + 20
    focused_by_tap = False
    while time.monotonic() < end:
        if not device.screen():
            continue
        tree = ET.fromstring(device.adb("exec-out", "cat", "/data/local/tmp/pixeval-chapter-window.xml"))
        # The platform SearchView's input is a SearchAutoComplete, which can
        # report AutoCompleteTextView instead of EditText to accessibility.
        field = next((node for node in tree.iter("node")
                      if node.get("package") in {"com.android.documentsui", "com.google.android.documentsui"}
                      and (node.get("class", "").endswith(("EditText", "AutoCompleteTextView", "SearchAutoComplete"))
                           or node.get("resource-id", "").rsplit("/", 1)[-1] in {"search_src_text", "search_input"})), None)
        if field is not None:
            if field.get("focused") == "true":
                break
            if not focused_by_tap:
                device.tap(tuple(map(int, re.findall(r"-?\d+", field.get("bounds", "")))))
                focused_by_tap = True
    else:
        raise RuntimeError("DocumentsUI did not focus its search field")
    device.shell("input", "text", name)
    device.shell("input", "keyevent", "KEYCODE_ENTER")
    end = time.monotonic() + 35
    while time.monotonic() < end:
        bounds, labels = result()
        if bounds:
            device.tap(bounds)
            return
    raise RuntimeError(f"Downloads search returned no exact selectable row for {name}: {list(labels)}")


def pre_ui_reference(device):
    digest = os.environ.get("PIXEVAL_PRE_UI_REFERENCE_SHA256")
    if not digest:
        return False
    if device.package != "io.github.pixeval.tests.uicandidate" or not re.fullmatch(r"[0-9a-f]{64}", digest):
        raise RuntimeError("Historical navigation requires the isolated candidate and its exact SHA-256")
    location = device.shell("pm", "path", device.package)
    if not re.fullmatch(r"package:/data/app/[^\s]+/base\.apk", location):
        raise RuntimeError(f"Unexpected installed APK location: {location}")
    if device.shell("sha256sum", location.removeprefix("package:")).split()[0] != digest:
        raise RuntimeError("Historical navigation does not match the installed candidate")
    return True


def open_epub(device, name=BOOK.name):
    device.shell("am", "start", "-S", "-W", "-f", "0x10008000", "-n",
                 device.package + "/com.longbridge.nsh.AppActivity")
    if pre_ui_reference(device):
        device.wait("本地作品流")
    else:
        open_downloads(device)
    device.tap(reveal(device, "选择小说文件"))
    downloads(device)
    choose_download_document(device, name)
    device.wait("打开小说目录")


def first_chapter(device, name=BOOK.name):
    open_epub(device, name)
    screen = device.wait("打开小说目录")
    current = next(int(m[1]) for label in screen if (m := re.fullmatch(r"目录 · (\d+) / 75", label)))
    # Unmeasured setup. Explicit turns also reset a previously scrolled first
    # chapter without clearing application data or fighting the sheet's swipe gesture.
    if current == 1:
        device.tap(screen["下一页"])
        current = 2
        screen = device.wait("目录 · 2 / 75")
    while current > 1:
        device.tap(screen["上一页"])
        current -= 1
        screen = device.wait(f"目录 · {current} / 75")


def frame_summary(timings):
    values = sorted(duration for duration, _ in timings)
    deadlines = [miss for _, miss in timings if miss is not None]
    return {
        "frames": len(values), "p95_ms": round(values[math.ceil(.95 * len(values)) - 1], 2) if values else None,
        "over_16_67_ms": sum(value > 1000 / 60 for value in values),
        "missed_deadlines": sum(deadlines) if deadlines else None, "frames_with_deadline": len(deadlines),
    }


def measure(device, name=BOOK.name):
    first_chapter(device, name)
    current = 1
    phases = {"open": [], "select": [], "dismiss": []}
    stage_times = {phase: {} for phase in phases}
    memory = []
    previous = device.article().tobytes()
    device.shell("dumpsys", "gfxinfo", PACKAGE, "reset")
    seen = set(dict(frames(device.shell("dumpsys", "gfxinfo", PACKAGE, "framestats"))))

    def capture(phase):
        records = {}
        for frame, timing in frames(device.shell("dumpsys", "gfxinfo", PACKAGE, "framestats"), records):
            if frame not in seen:
                phases[phase].append(timing)
                for label, value in records[frame].items():
                    stage_times[phase].setdefault(label, []).append(value)
                seen.add(frame)

    for cycle in range(20):
        device.choose("打开小说目录")
        other = current + 1
        target = f"第 {other} 页 · Chapter {other:02}"
        menu = device.wait("目录", target)
        capture("open")
        if cycle % 2 == 0:
            device.tap(menu[target])
            current = other
        else:
            device.shell("input", "keyevent", "4")
        screen = device.wait(f"目录 · {current} / 75")
        headings = {label for label in screen if re.fullmatch(r"Chapter \d+", label)}
        if headings and headings != {f"Chapter {current:02}"}:
            raise RuntimeError(f"Unexpected chapter heading: {headings}")
        # Chromium sometimes omits its virtual accessibility children after closing
        # a modal. Verify the rendered paragraphs even when only the WebView is exposed.
        article = device.article()
        if min(sum(article.histogram()[:100]), sum(article.histogram()[155:])) < 500:
            raise RuntimeError(f"Missing chapter text at cycle {cycle + 1}")
        pixels = article.tobytes()
        if (pixels == previous) != (cycle % 2 == 1):
            raise RuntimeError(f"Chapter pixels did not match the action at cycle {cycle + 1}")
        previous = pixels
        capture("select" if cycle % 2 == 0 else "dismiss")
        info = device.shell("dumpsys", "meminfo", PACKAGE)
        pss = re.search(r"TOTAL PSS:\s*(\d+)|^\s*TOTAL\s+(\d+)", info, re.M)
        if pss:
            memory.append(int(pss[1] or pss[2]))
    summary = frame_summary([frame for group in phases.values() for frame in group])
    if not summary["frames"]:
        raise RuntimeError("No valid frames")
    return {
        "sdk": device.shell("getprop", "ro.build.version.sdk"),
        "abi": device.shell("getprop", "ro.product.cpu.abi"),
        "size": device.shell("wm", "size"), "density": device.shell("wm", "density"),
        "cycles": 20, "chapter_changes": 10, "dismissals": 10,
        **summary, "phases": {name: frame_summary(group) for name, group in phases.items()},
        "stage_p95_ms": {phase: {name: round(sorted(samples)[math.ceil(.95 * len(samples)) - 1], 2)
                                for name, samples in stages.items()} for phase, stages in stage_times.items()},
        "app_pss_kib": memory,
    }


def verify_position(device, check_theme=False, name=BOOK.name):
    first_chapter(device, name)
    device.choose("下一页")
    screen = device.wait("目录 · 2 / 75")
    before = device.article()
    footer = screen["打开小说目录"]
    x = str((footer[0] + footer[2]) // 2)
    device.shell("input", "swipe", x, str(int(footer[1] * .8)), x, str(int(footer[1] * .3)), "450")
    time.sleep(.8)
    screen = device.wait("目录 · 2 / 75")
    paragraphs = [(label, bounds[1]) for label, bounds in screen.items()
                  if label.startswith("Body 2 paragraph ") and footer[1] * .25 < bounds[1] < footer[1] * .75]
    reference = min(paragraphs, key=lambda item: abs(item[1] - footer[1] / 2)) if paragraphs else None
    anchored = device.article()
    if before.tobytes() == anchored.tobytes():
        raise RuntimeError("The paragraph did not scroll")

    def same_paragraph():
        inner = anchored.crop((0, 4, anchored.width, anchored.height - 4))
        deadline = time.monotonic() + 20
        while time.monotonic() < deadline:
            screen = device.wait("目录 · 2 / 75")
            if reference and reference[0] in screen:
                if abs(screen[reference[0]][1] - reference[1]) <= 4:
                    return
                continue
            # Chromium can omit virtual children after a modal. Compare pixels
            # when necessary, allowing the same four-pixel rounding tolerance.
            current = device.article()
            for dy in range(-4, 5):
                sample = current.crop((0, 4 + dy, current.width, current.height - 4 + dy))
                if ImageStat.Stat(ImageChops.difference(inner, sample)).mean[0] <= 1:
                    return
        raise RuntimeError(f"Expected paragraph and position {reference}, visible bounds {screen.get(reference[0]) if reference else None}")

    if check_theme:
        def theme(name):
            device.choose("打开小说排版")
            device.tap(reveal(device, name))
            device.choose("应用")
            device.wait("目录 · 2 / 75")

        def black_page():
            deadline = time.monotonic() + 15
            while time.monotonic() < deadline:
                if ImageStat.Stat(device.article()).median[0] < 12:
                    return
            raise RuntimeError("The selected black background was not rendered")

        theme("纯黑")
        try:
            black_page()
            open_epub(device, name)
            black_page()
        finally:
            theme("跟随系统")
        same_paragraph()

    device.choose("打开小说目录")
    device.wait("第 2 页 · Chapter 02")
    device.shell("input", "keyevent", "4")
    same_paragraph()
    device.choose("打开小说目录")
    device.choose("第 2 页 · Chapter 02")
    same_paragraph()
    rotation = {key: device.shell("settings", "get", "system", key)
                for key in ("accelerometer_rotation", "user_rotation")}
    try:
        device.shell("settings", "put", "system", "accelerometer_rotation", "0")
        device.choose("打开小说目录")
        for orientation in ("1", "0"):
            device.shell("settings", "put", "system", "user_rotation", orientation)
            deadline = time.monotonic() + 20
            while time.monotonic() < deadline:
                image = device.screenshot()
                if (image.width > image.height) == (orientation == "1"):
                    device.wait("目录", "第 2 页 · Chapter 02")
                    break
            else:
                raise RuntimeError("Contents did not follow device rotation")
        device.shell("input", "keyevent", "4")
        same_paragraph()
    finally:
        for key, value in rotation.items():
            if value == "null":
                device.shell("settings", "delete", "system", key)
            else:
                device.shell("settings", "put", "system", key, value)
    open_epub(device, name)
    same_paragraph()
    return {"sdk": device.shell("getprop", "ro.build.version.sdk"), "restored_chapter": 2, "theme_checked": check_theme,
            "paragraph_after_dismiss_reselect_rotate_restart": "passed"}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--evidence", type=Path, help="save per-operation frame percentiles, cycle counts and PSS")
    parser.add_argument("--check-position", action="store_true",
                        help="verify paragraph retention across dismissal, reselection and process restart")
    parser.add_argument("--check-theme", action="store_true",
                        help="on a test profile with default colors, also check black theme, restart, and return to system theme")
    args = parser.parse_args()
    device = Device(args.serial)
    digest = hashlib.sha256(BOOK.read_bytes()).hexdigest()
    # A fresh private test name also lets the latest-file view show this copy
    # without scanning older unrelated Downloads. Never overwrite an existing file.
    name = f"{BOOK.stem}-{uuid.uuid4().hex[:12]}{BOOK.suffix}"
    remote = "/sdcard/Download/" + name
    if device.shell("sh", "-c", f"'test ! -e {remote} && echo vacant'") != "vacant":
        raise RuntimeError(f"Fixture destination is already occupied: {remote}")
    try:
        device.adb("push", str(BOOK), remote)
        if device.shell("sha256sum", remote).split()[0] != digest:
            raise AssertionError("The file picker must receive the exact 75-chapter export")
        result = verify_position(device, args.check_theme, name) if args.check_position or args.check_theme else measure(device, name)
        result.update(fixture_sha256=digest, fixture_basename=name)
    finally:
        device.shell("rm", "-f", remote)
    if args.evidence:
        args.evidence.mkdir(parents=True, exist_ok=True)
        (args.evidence / "chapter-metrics.json").write_text(json.dumps(result, indent=2)+"\n", encoding="utf-8")
    print(json.dumps(result, ensure_ascii=False))
