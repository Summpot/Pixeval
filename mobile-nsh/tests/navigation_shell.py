"""Audit the guest landing page, persistent tabs and tablet sidebar in the installed Pixeval app.

    python tests/navigation_shell.py emulator-5594 --apk C:/path/to/Pixeval.apk --output .nsh/reports/navigation
"""

import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import time
import xml.etree.ElementTree as ET

from chapter_turns import Device, PACKAGE, navigation_alias


def check(condition, message):
    if not condition:
        raise AssertionError(message)


def snapshot(d, out, name, *, ids=(), text=None, focused_search=False):
    """Save the same native tree used for the bounds assertions, and its raw screenshot."""
    path = "/data/local/tmp/pixeval-nav-window.xml"
    deadline = time.monotonic() + 40
    by_id, labels = {}, set()
    while time.monotonic() < deadline:
        try:
            if "dumped to" not in d.shell("uiautomator", "dump", path):
                continue
            xml = d.adb("exec-out", "cat", path)
            (out / (name + ".xml")).write_text(xml, encoding="utf-8")
            by_id, labels = {}, set()
            for node in ET.fromstring(xml).iter("node"):
                if node.get("package") != d.package:
                    continue
                node_id = node.get("resource-id", "").split("/")[-1]
                if node_id:
                    by_id[node_id] = node
                for label in (node.get("text"), node.get("content-desc")):
                    if label:
                        labels.update((label, navigation_alias(label)))
            focused = not focused_search or any(
                n.get("class") == "android.widget.EditText" and n.get("focused") == "true"
                for n in by_id.get("search-words", ET.Element("missing")).iter("node"))
            if all(key in by_id for key in ids) and (text is None or text in labels) and focused:
                break
        except (subprocess.CalledProcessError, subprocess.TimeoutExpired, ET.ParseError):
            continue
    else:
        raise RuntimeError(f"{name}: missing {set(ids)-by_id.keys()} or {text!r}; visible {sorted(labels)}")
    png = subprocess.check_output(["adb", "-s", d.serial, "exec-out", "screencap", "-p"], timeout=30)
    (out / (name + ".png")).write_bytes(png)
    return by_id, labels


def bounds(node):
    values = tuple(map(int, re.findall(r"-?\d+", node.get("bounds", ""))))
    check(len(values) == 4 and values[2] > values[0] and values[3] > values[1], f"Empty {node.attrib}")
    return values


def geometry(nodes, width, height, wide):
    tabs = {key: bounds(node) for key, node in nodes.items() if key.startswith("nav-tab-")}
    check(2 <= len(tabs) <= 5 and "nav-tab-More" in tabs and "nav-tab-Search" in tabs,
          f"Missing the default Search/More tabs: {tabs}")
    for name, (x, y, r, b) in tabs.items():
        node = nodes[name]
        check(node.get("clickable") == "true" and node.get("content-desc"), f"Unlabeled/inert tab {node.attrib}")
        check(0 <= x < r <= width and 0 <= y < b <= height and r-x >= 44 and b-y >= 44,
              f"{name} bounds {(x,y,r,b)} in {width}×{height} at 160 dpi")
    axis = 1 if wide else 0
    ordered = sorted(tabs.values(), key=lambda box: box[axis])
    for first, second in zip(ordered, ordered[1:]):
        check(first[axis+2] <= second[axis], f"Overlapping tabs {first} and {second}")
    if wide:
        check(max(b[2] for b in ordered) < width / 3, f"Sidebar does not occupy the left edge {tabs}")
    else:
        check(ordered[0][0] >= 4 and width - ordered[-1][2] >= 4, f"Bottom bar edge clearance {tabs}")
        check(min(b[1] for b in ordered) > height * .65, f"Navigation is outside the bottom area {tabs}")
    return tabs


def selected(nodes, tab):
    active = [key for key, node in nodes.items() if key.startswith("nav-tab-") and node.get("selected") == "true"]
    check(active == ["nav-tab-"+tab], f"Expected {tab} to be the single selected tab, got {active}")


def input_value(nodes):
    editors = [n for n in nodes["search-words"].iter("node") if n.get("class") == "android.widget.EditText"]
    check(len(editors) == 1, "Search control must expose exactly one editable field")
    return editors[0].get("text")


def status_bar(d):
    windows = d.shell("dumpsys", "window", "windows")
    window = re.search(r"^\s*Window #\d+ Window\{[^}]* StatusBar\}:.*?(?=^\s*Window #\d+ Window|\Z)",
                       windows, re.MULTILINE | re.DOTALL)
    check(window, "WindowManager did not report the system status bar")
    frame = re.search(r"\b(?:mFrame|frame)=\[(\d+),(\d+)\]\[(\d+),(\d+)\]", window[0])
    check(frame and "mViewVisibility=0x0" in window[0], "The visible status bar has no measurable frame")
    return tuple(map(int, frame.groups()))


def verify_size(d, out, width, height):
    name = f"{width}x{height}"
    wide = width > height
    d.shell("wm", "size", name)
    d.shell("am", "start", "-S", "-W", "-n", d.package + "/com.longbridge.nsh.AppActivity")
    tiles = ("home-download", "home-local-feed", "home-illustrations", "home-books")
    home, labels = snapshot(d, out, name+"-home", ids=("home-account", "home-edit", "home-browser-login",
                                                        "home-token-login", "nav-tab-Search", *tiles))
    system = status_bar(d)
    header = {key: bounds(home[key]) for key in ("home-account", "home-edit")}
    for key, (x, y, r, b) in header.items():
        check(y >= system[3] and r-x >= 44 and b-y >= 44, f"{key} bounds {(x,y,r,b)} overlap status bar {system}")
    forbidden = {"API 请求设置", "屏蔽作者", "图片缓存", "配置迁移", "设置迁移", "订阅下载"}
    check(not forbidden.intersection(labels), f"Low-frequency actions on initial screen {forbidden.intersection(labels)}")
    first, second, third, fourth = [bounds(home[tile]) for tile in tiles]
    check(abs(first[1]-second[1]) <= 2 and abs(third[1]-fourth[1]) <= 2 and
          first[2] <= second[0] and third[2] <= fourth[0] and first[3] <= third[1],
          f"Offline shortcuts do not form a 2×2 grid: {first, second, third, fourth}")
    baseline = geometry(home, width, height, wide)
    d.tap(baseline["nav-tab-Search"])
    search, search_labels = snapshot(d, out, name+"-search", ids=("search-words", "nav-tab-More"))
    check(geometry(search, width, height, wide) == baseline, "Tabs moved after opening Search")
    selected(search, "Search")
    if wide:
        check("选择作品查看详情" in search_labels, "The idle tablet detail pane lacks its prompt")
    d.tap(bounds(search["search-words"]))
    snapshot(d, out, name+"-focus", ids=("search-words",), focused_search=True)
    word = "fir"
    for i, letter in enumerate(word):
        d.shell("input", "keyevent", "KEYCODE_"+letter.upper())
        d.wait(word[:i+1])
    if "mInputShown=true" in d.shell("dumpsys", "input_method"):
        d.shell("input", "keyevent", "4")
    typed, _ = snapshot(d, out, name+"-typed", ids=("nav-tab-More", "search-words"), text=word)
    check(input_value(typed) == word, "The typed search draft was not present before switching tabs")
    d.tap(bounds(typed["nav-tab-More"]))
    more, _ = snapshot(d, out, name+"-more", ids=("nav-tab-Search", "more-accounts"))
    check(geometry(more, width, height, wide) == baseline, "Tabs moved after opening More")
    selected(more, "More")
    d.tap(baseline["nav-tab-Search"])
    restored, _ = snapshot(d, out, name+"-restored", ids=("search-words",), text=word)
    check(input_value(restored) == word, "Search input did not retain its value")
    check(geometry(restored, width, height, wide) == baseline, "Tabs moved after restoring Search")
    selected(restored, "Search")
    return {"tab_bounds": baseline, "status_bar": system, "header_bounds": header,
            "guest_shortcuts": dict(zip(tiles, (first, second, third, fourth))),
            "restored_search": word, "tablet_empty_detail": wide}


def guest_return(d, out, width, height):
    name = f"{width}x{height}-guest"
    d.shell("wm", "size", f"{width}x{height}")
    d.shell("am", "start", "-S", "-W", "-n", d.package + "/com.longbridge.nsh.AppActivity")
    d.choose("id:nav-tab-WorkRecommended")
    feed, _ = snapshot(d, out, name+"-feed", text="登录以浏览作品")
    selected(feed, "WorkRecommended")
    tree = ET.parse(out / (name+"-feed.xml"))
    buttons = [n for n in tree.iter("node") if n.get("package") == d.package and n.get("clickable") == "true"
               and any(navigation_alias(child.get(key, "")) == "登录以浏览作品"
                       for child in n.iter("node") for key in ("text", "content-desc"))]
    check(len(buttons) == 1, "Expected one clickable sign-in control in the discovery pane")
    target = bounds(buttons[0])
    d.tap(target)
    snapshot(d, out, name+"-account", text="使用浏览器登录 Pixiv")
    d.shell("input", "keyevent", "4")
    restored, _ = snapshot(d, out, name+"-back-to-feed", text="登录以浏览作品")
    selected(restored, "WorkRecommended")
    d.shell("input", "keyevent", "4")
    home, _ = snapshot(d, out, name+"-back-to-home", ids=("home-browser-login",))
    selected(home, "Home")
    return {"login_bounds": target, "route": ["WorkRecommended", "Accounts", "WorkRecommended", "Home"]}


def candidate_identity(d, apk):
    sdk, abi = d.shell("getprop", "ro.build.version.sdk"), d.shell("getprop", "ro.product.cpu.abi")
    check(d.serial.startswith("emulator-") and d.shell("getprop", "ro.kernel.qemu") == "1" and
          sdk in ("26", "37") and abi == "x86_64", f"Wrong target {d.serial} {sdk} {abi}")
    device_apk = d.shell("pm", "path", d.package)
    check(device_apk.startswith("package:"), f"Install the candidate for {d.package}")
    digest = hashlib.sha256(apk.read_bytes()).hexdigest()
    installed = d.shell("sha256sum", device_apk.removeprefix("package:")).split()[0]
    check(digest == installed, f"Installed APK SHA-256 differs: {installed} vs {digest}")
    return {"serial": d.serial, "api": sdk, "abi": abi, "package": d.package, "sha256": installed}


def run(d, apk, output, account_return=False):
    identity = candidate_identity(d, apk)
    sdk = identity["api"]
    output = output / ("api-"+sdk)
    output.mkdir(parents=True, exist_ok=True)
    report = {**identity, "account": "local guest", "scenarios": {}}
    overrides = {}
    for key in ("density", "size"):
        prior = re.search(r"Override [^:]+:\s*(\S+)", d.shell("wm", key))
        overrides[key] = prior[1] if prior else "reset"
    scale = d.shell("settings", "get", "system", "font_scale")
    try:
        d.shell("settings", "put", "system", "font_scale", "1.0")
        d.shell("wm", "density", "160")
        sizes = ((1024, 768), (390, 844)) if account_return else ((390, 844), (360, 800), (1024, 768))
        verify = guest_return if account_return else verify_size
        for width, height in sizes:
            report["scenarios"][f"{width}x{height}"] = verify(d, output, width, height)
        report["status"] = "passed"
    except Exception as error:
        report.update(status="failed", error=str(error))
        raise
    finally:
        (output / "measurements.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        for key, prior in overrides.items():
            d.shell("wm", key, prior)
        if scale == "null":
            d.shell("settings", "delete", "system", "font_scale")
        else:
            d.shell("settings", "put", "system", "font_scale", scale)
    print(json.dumps(report))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--apk", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--guest-return", action="store_true", help="tap the guest sign-in prompt and trace both Back actions")
    args = parser.parse_args()
    run(Device(args.serial, PACKAGE), args.apk, args.output, args.guest_return)
