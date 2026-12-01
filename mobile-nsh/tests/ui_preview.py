"""Measure real component pixels in the independent Android UI preview.

From mobile-nsh, build UiPreview.tsx with "nsh package" and
--target android --abi x86_64 --id io.github.pixeval.tests.uipreview.
Install the resulting APK first, then run:
    python tests/ui_preview.py emulator-5594 --output .nsh/reports/ui-preview
"""

import argparse
from collections import Counter
import io
import json
from pathlib import Path
import re
import subprocess
import time
import xml.etree.ElementTree as ET

from PIL import Image, ImageChops
from chapter_turns import Device


PACKAGE = "io.github.pixeval.tests.uipreview"
ACTIVITY = PACKAGE + "/com.longbridge.nsh.AppActivity"


def require(condition, message):
    if not condition:
        raise AssertionError(message)


def luminance(rgb):
    channels = [value / 255 for value in rgb]
    linear = [v / 12.92 if v <= .04045 else ((v + .055) / 1.055) ** 2.4 for v in channels]
    return .2126 * linear[0] + .7152 * linear[1] + .0722 * linear[2]


def contrast(a, b):
    low, high = sorted((luminance(a), luminance(b)))
    return (high + .05) / (low + .05)


def ink_and_surface(region):
    # Small antialiased fringes and incidental single pixels are not text ink.
    counts = Counter({rgb: count for count, rgb in region.getcolors(region.width * region.height)})
    background = counts.most_common(1)[0][0]
    ink = max((rgb for rgb, count in counts.items() if count >= 8),
              key=lambda rgb: contrast(rgb, background))
    return background, ink


def capture(d, out, name, control):
    path = "/data/local/tmp/pixeval-ui-preview.xml"
    deadline = time.monotonic() + 35
    while time.monotonic() < deadline:
        try:
            if "dumped to" not in d.shell("uiautomator", "dump", path):
                continue
            xml = d.adb("exec-out", "cat", path)
            (out / (name + ".xml")).write_text(xml, encoding="utf-8")
            nodes = {}
            for node in ET.fromstring(xml).iter("node"):
                if node.get("package") != PACKAGE:
                    continue
                bounds = tuple(map(int, re.findall(r"-?\d+", node.get("bounds", ""))))
                if len(bounds) != 4 or bounds[0] >= bounds[2] or bounds[1] >= bounds[3]:
                    continue
                for label in (node.get("resource-id", "").split("/")[-1], node.get("text"), node.get("content-desc")):
                    if label:
                        nodes.setdefault(label, bounds)
            if control in nodes:
                break
        except (ET.ParseError, subprocess.CalledProcessError, subprocess.TimeoutExpired):
            continue
    else:
        raise RuntimeError(f"{control!r} missing; see {out / (name + '.xml')}")
    data = subprocess.check_output(["adb", "-s", d.serial, "exec-out", "screencap", "-p"], timeout=30)
    (out / (name + ".png")).write_bytes(data)
    image = Image.open(io.BytesIO(data)).convert("RGB")
    require(image.size == d.input_size(), f"Capture {image.size} and UI coordinate space differ. Reset wm size.")
    return image, nodes


def bounds(nodes, *names):
    for name in names:
        if name in nodes:
            return nodes[name]
    raise AssertionError(f"No bounds for {names}. Observed {list(nodes)}")


def measure_text(image, area, name):
    x, y, r, b = area
    # Exclude rounded outlines, while keeping the baseline in the centered text row.
    pad_x, pad_y = min(6, (r - x) // 8), (b - y) // 4
    surface, ink = ink_and_surface(image.crop((x + pad_x, y + pad_y, r - pad_x, b - pad_y)))
    ratio = contrast(surface, ink)
    require(ratio >= 4.5, f"{name}: text contrast {ratio:.2f} ({surface}, {ink})")
    return {"surface": surface, "ink": ink, "contrast": round(ratio, 2)}


def measure_progress(image, area, target):
    x, y, r, b = area
    width = r - x
    row = [image.getpixel((px, (y + b) // 2)) for px in range(x, r)]
    fill, track = row[width // 10], row[9 * width // 10]
    ratio = contrast(fill, track)
    require(ratio >= 3, f"Progress fill/track contrast {ratio:.2f} ({fill}, {track})")
    # Use the central scanline away from rounded end caps. The first transition
    # from fill to track should fall at the requested fraction of the full bar.
    end = next((i for i in range(width // 10, width * 9 // 10) if row[i] == track), None)
    require(end is not None and abs(end / width - target) <= .035,
            f"Progress pixels stop at {end}/{width}, expected {target:.0%}")
    return {"fill": fill, "track": track, "contrast": round(ratio, 2), "fraction": round(end / width, 3)}


def measure_switch(before, after, area):
    off, on = before.crop(area), after.crop(area)
    delta = ImageChops.difference(off, on).point(lambda v: 255 if v > 12 else 0)
    changed = delta.getbbox()
    require(changed is not None, "Switch pixels did not change on activation")
    x, y, r, b = changed
    require(r - x >= 16 and b - y >= 8, f"Switch changed only {changed}")
    result = {}
    for state, view in (("off", off), ("on", on)):
        cy = (y + b) // 2
        left = view.getpixel((round(x + .24 * (r - x)), cy))
        right = view.getpixel((round(x + .76 * (r - x)), cy))
        ratio = contrast(left, right)
        require(ratio >= 3, f"Switch {state} thumb/track contrast {ratio:.2f} ({left}, {right})")
        result[state] = {"left": left, "right": right, "contrast": round(ratio, 2)}
    return result


def expected_surfaces(d, sdk, mode):
    if sdk == 26:
        theme = Path(__file__).resolve().parents[1] / "nsh.json"
        tokens = json.loads(theme.read_text(encoding="utf-8"))["theme"]["cssVars"][mode]
        return {name: (key, tuple(bytes.fromhex(tokens[key].lstrip("#")))) for name, key in
                (("page", "background"), ("card", "card"), ("field", "field"), ("button", "primary"))}
    tones = (("neutral1_50", "neutral1_0", "neutral2_100", "accent1_600") if mode == "light" else
             ("neutral1_1000", "neutral1_900", "neutral2_800", "accent1_200"))
    expected = {}
    for name, tone in zip(("page", "card", "field", "button"), tones):
        resource = "android:color/system_" + tone
        value = d.shell("cmd", "overlay", "lookup", "android", resource)
        color = re.search(r"#ff([0-9a-fA-F]{6})\b", value)
        require(color, f"Missing Android resource {resource}: {value}")
        expected[name] = resource, tuple(bytes.fromhex(color[1]))
    return expected


def verify_mode(d, out, sdk, mode):
    d.shell("cmd", "uimode", "night", "yes" if mode == "dark" else "no")
    d.shell("am", "start", "-S", "-W", "-n", ACTIVITY)
    initial, off = capture(d, out, mode + "-off", "Thirty percent")
    button = bounds(off, "preview-button", "Apply sample")
    switch = bounds(off, "preview-switch", "Sample setting")
    progress = bounds(off, "preview-progress", "Sample progress")
    surfaces = {name: measure_text(initial, area, name) for name, area in (
        ("page", bounds(off, "Surface preview")), ("card", bounds(off, "Card sample")),
        ("button", button), ("field", bounds(off, "preview-field", "Sample folder", "Folder sample")),
    )}
    page = surfaces["page"]["surface"]
    require((luminance(page) < .25) == (mode == "dark"), f"Wrong {mode} page surface: {page}")
    for name, (source, expected) in expected_surfaces(d, sdk, mode).items():
        observed = surfaces[name]["surface"]
        require(max(abs(l - r) for l, r in zip(observed, expected)) <= 3,
                f"{name} rendered {observed}, expected {source} {expected}")
        surfaces[name].update(palette_source=source, expected=expected)
    for first, second in (("page", "card"), ("field", "card"), ("button", "card")):
        a, b = surfaces[first]["surface"], surfaces[second]["surface"]
        require(max(abs(l - r) for l, r in zip(a, b)) >= 6, f"{first}/{second} surfaces indistinguishable: {a}, {b}")
    require(contrast(surfaces["button"]["surface"], surfaces["card"]["surface"]) >= 3,
            "Primary action does not stand out against its card")
    low = measure_progress(initial, progress, .3)
    d.tap(switch)
    active, on = capture(d, out, mode + "-on", "Seventy percent")
    high = measure_progress(active, bounds(on, "preview-progress", "Sample progress"), .7)
    switch_colors = measure_switch(initial, active, switch)
    d.tap(button)
    d.wait("Saved sample")
    return {"text": surfaces, "switch": switch_colors, "progress": [low, high], "button_activation": True,
            "size": initial.size, "switch_bounds": switch, "progress_bounds": progress}


def check(d, output):
    sdk = int(d.shell("getprop", "ro.build.version.sdk"))
    abi = d.shell("getprop", "ro.product.cpu.abi")
    require(d.serial.startswith("emulator-") and d.shell("getprop", "ro.kernel.qemu") == "1"
            and abi == "x86_64" and sdk in (26, 37), f"Expected API 26/37 x86_64 emulator, got {sdk} {abi}")
    apk = d.shell("pm", "path", PACKAGE)
    require(apk.startswith("package:"), f"Install the isolated preview APK ({PACKAGE})")
    report = {"serial": d.serial, "sdk": sdk, "abi": abi, "package": PACKAGE, "entry": ACTIVITY,
              "installed_sha256": d.shell("sha256sum", apk.removeprefix("package:")).split()[0],
              "source": "fixed UI samples", "modes": {}}
    original = d.shell("cmd", "uimode", "night").split(":")[-1].strip()
    require(original in {"no", "yes", "auto"}, f"Unknown system night mode {original!r}")
    out = output / f"api-{sdk}"
    out.mkdir(parents=True, exist_ok=True)
    override = re.search(r"Override size:\s*(\d+x\d+)", d.shell("wm", "size"))
    reset_size = bool(override and d.input_size() != d.screenshot().size)
    try:
        if reset_size:
            # API 26 can expose logical accessibility coordinates inside a
            # letterboxed physical screencap after wm size. Use native pixels.
            report["restored_size_override"] = override[1]
            d.shell("wm", "size", "reset")
        for mode in ("light", "dark"):
            report["modes"][mode] = verify_mode(d, out, sdk, mode)
        report["status"] = "passed"
    except Exception as error:
        report.update(status="failed", error=str(error))
        raise
    finally:
        (out / "measurements.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        d.shell("cmd", "uimode", "night", original)
        if reset_size:
            d.shell("wm", "size", override[1])
    print(json.dumps(report))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--output", type=Path, default=Path(__file__).resolve().parents[1] / ".nsh/reports/ui-preview")
    args = parser.parse_args()
    check(Device(args.serial, PACKAGE), args.output)
