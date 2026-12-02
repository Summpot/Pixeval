"""Measure the guest home inside the ordinary Android application from native bounds and pixels."""
from collections import Counter
import io
import json
import math
from pathlib import Path
import re

from PIL import Image, ImageStat
from home_rail import screenshot_viewport
from navigation_shell import bounds
from ui_preview import contrast


# The resource names are the Android contract implemented by PixevalAppearance.java.
# Pre-Monet Android uses the ordinary app's bundled theme.
SYSTEM_COLORS = {
    "light": {"background": "neutral1_50", "card": "neutral1_0", "card-foreground": "neutral1_900",
              "primary": "accent1_600", "primary-foreground": "accent1_0", "muted-foreground": "neutral2_600"},
    "dark": {"background": "neutral1_1000", "card": "neutral1_900", "card-foreground": "neutral1_50",
             "primary": "accent1_200", "primary-foreground": "accent1_800", "muted-foreground": "neutral2_200"},
}


def reference_palette(device, mode):
    roles = SYSTEM_COLORS[mode]
    dynamic = int(device.shell("getprop", "ro.build.version.sdk")) >= 31
    if not dynamic:
        config = json.loads((Path(__file__).resolve().parents[1] / "nsh.json").read_text(encoding="utf-8"))
        theme = config["theme"]["cssVars"][mode]
        return {role: {"source": f"nsh.json/{mode}/{role}", "rgb": tuple(bytes.fromhex(theme[role][1:]))}
                for role in roles}

    palette = {}
    for role, resource in roles.items():
        name = "android:color/system_" + resource
        value = device.shell("cmd", "overlay", "lookup", "android", name)
        match = re.search(r"#ff([0-9a-f]{6})\b", value, re.I)
        if not match:
            raise ValueError(f"Missing Android color {name} for {role}: {value!r}")
        palette[role] = {"source": name, "rgb": tuple(bytes.fromhex(match[1]))}
    return palette


def delta(first, second):
    return max(abs(a - b) for a, b in zip(first, second))


def text_node(control, *, before=None):
    candidates = [n for n in control.iter("node") if n.get("text")
                  and (before is None or bounds(n)[3] <= before)]
    if not candidates:
        raise AssertionError(f"Missing rendered text in {control.get('resource-id')}")
    # The welcome card has a separate heading and body. Use its body for normal-size contrast.
    return candidates[-1]


def icon_node(control):
    for n in control.iter("node"):
        if n is not control and not len(n) and not (n.get("text") or n.get("content-desc")) and n.get("class") in (
                "android.view.View", "android.widget.ImageView"):
            return n
    raise AssertionError(f"Missing native icon bounds in {control.get('resource-id')}")


def physical_box(box, logical_size, viewport):
    px, py, pr, pb = viewport
    width, height = logical_size
    x, y, right, bottom = box
    return (px + round(x * (pr-px) / width), py + round(y * (pb-py) / height),
            px + round(right * (pr-px) / width), py + round(bottom * (pb-py) / height))


def measure_guest(image, nodes, palette, mode, logical_size, viewport):
    """Return measurements and all color failures, including the actual pixels on failure."""
    failures = []
    surfaces, marks = {}, {}
    image = image.convert("RGB")

    def histogram(box):
        sample = physical_box(box, logical_size, viewport)
        x, y, right, bottom = sample
        if not (0 <= x < right <= image.width and 0 <= y < bottom <= image.height):
            raise AssertionError(f"Physical sampling area {sample} for logical {box} is outside {image.size}")
        area = image.crop(sample)
        return Counter({color: count for count, color in area.getcolors(area.width * area.height)})

    def surface(name, box, role):
        counts = histogram(box)
        rgb, pixels = counts.most_common(1)[0]
        fraction = pixels / sum(counts.values())
        error = delta(rgb, palette[role]["rgb"])
        surfaces[name] = {"bounds": box, "physical_bounds": physical_box(box, logical_size, viewport),
                          "token": role, "rgb": rgb, "dominant_fraction": round(fraction, 4),
                          "max_channel_error": error}
        if error > 4 or fraction < .5:
            failures.append(f"{name} {rgb} occupies {fraction:.1%}; expected {role} {palette[role]['rgb']}")
        return rgb

    def mark(name, node, role, minimum_contrast, *, on=None):
        box = bounds(node)
        counts = histogram(box)
        background = counts.most_common(1)[0][0]
        expected = palette[role]["rgb"]
        # A glyph edge is a blend of the ink and its surface. On API 26 the physical
        # compositor also resamples 12sp text when the logical display is overridden.
        # Require the sampled hue to lie on this specific RGB blend line. Measure
        # contrast from actual high-coverage pixels, never from the reference ink.
        direction = [a - b for a, b in zip(expected, background)]
        length = sum(channel * channel for channel in direction)
        painted = []
        for color, count in counts.items():
            weight = sum((a - b) * channel for a, b, channel in zip(color, background, direction)) / max(length, 1)
            blend = tuple(b + weight * channel for b, channel in zip(background, direction))
            if .5 <= weight <= 1.08 and delta(color, blend) <= 9:
                painted.append((weight, color, count))
        samples = sum(count for _, _, count in painted)
        # Keep the observed, non-interpolated 90th percentile. Also locate
        # independent stroke cores, so one extreme physical pixel cannot pass.
        required_contrast_pixels = max(4, math.ceil(samples / 100))
        solid = {color for _, color, _ in painted if contrast(color, background) >= minimum_contrast}
        contrast_pixels = sum(counts[color] for color in solid)
        ink = min(counts, key=lambda color: delta(color, expected))
        coverage, rank = 0, 0
        for weight, color, count in sorted(painted):
            rank += count
            if rank >= math.ceil(samples * .9):
                coverage, ink = weight, color
                break
        ratio = contrast(ink, background)
        left, top, right, bottom = physical_box(box, logical_size, viewport)
        gap = max(2, round(min(right - left, bottom - top) / 8))
        points = [(x, y) for y in range(top, bottom) for x in range(left, right) if image.getpixel((x, y)) in solid]
        # The More icon consists of three separate dots. Four independent
        # positions are appropriate for text and three for these small icons.
        required_anchors = 4 if node.get("text") else 3
        anchors = []
        if points:
            anchors.append(points[0])
            for _ in range(required_anchors - 1):
                distance, point = max((min((x-a)**2 + (y-b)**2 for a, b in anchors), (x, y)) for x, y in points)
                if distance < gap * gap:
                    break
                anchors.append(point)
        # Multiple solid/near-solid pixels must form the requested ink within this specific
        # text or icon node, and must differ from the surrounding paint inside that node.
        required = max(4, min(12, sum(counts.values()) // 100))
        marks[name] = {"bounds": box, "physical_bounds": physical_box(box, logical_size, viewport),
                       "token": role, "rgb": ink, "surface": background, "ink_pixels": samples,
                       "sampled_coverage": round(coverage, 3),
                       "required_ink_pixels": required, "contrast": round(ratio, 3), "ink_coverage_percentile": 90,
                       "pixels_meeting_contrast": contrast_pixels, "required_contrast_pixels": required_contrast_pixels,
                       "stroke_core_spacing_px": gap, "required_stroke_cores": required_anchors, "stroke_cores": [
                           {"xy": xy, "rgb": image.getpixel(xy), "contrast": round(contrast(image.getpixel(xy), background), 3)}
                           for xy in anchors],
                       "required_contrast": minimum_contrast}
        if node.get("text"):
            marks[name]["text"] = node.get("text")
        else:
            # Reuse the content-image nonblank threshold for these glyph ROIs.
            variance = ImageStat.Stat(image.crop((left, top, right, bottom))).var
            marks[name]["channel_variances"] = [round(value, 3) for value in variance]
            marks[name]["minimum_max_channel_variance"] = 400
            if max(variance) < 400:
                failures.append(f"{name} maximum RGB channel variance {max(variance):.2f} < 400")
        if (samples < required or contrast_pixels < required_contrast_pixels or len(anchors) < required_anchors
                or ratio < minimum_contrast):
            failures.append(f"{name} has {samples}/{required} ink pixels and {contrast_pixels}/{required_contrast_pixels} "
                            f"pixels at contrast {minimum_contrast}:1 across {len(anchors)}/{required_anchors} stroke "
                            f"cores; sampled contrast {ratio:.2f}")
        if on is not None and delta(background, on) > 5:
            failures.append(f"{name} background {background} differs from its measured surface {on}")

    page = bounds(nodes["home-ready"])
    card = bounds(nodes["home-welcome"])
    button_node = nodes["home-browser-login"]
    button = bounds(button_node)
    active, inactive = nodes["nav-tab-Home"], nodes["nav-tab-More"]
    if active.get("selected") != "true" or inactive.get("selected") == "true":
        failures.append("Guest home is not the selected top-level tab")
    nav = "navigation-rail" if "navigation-rail" in nodes else "navigation-bar"
    # The padding columns remain uncovered even as text wraps at 200% or the navigation moves left.
    left = (page[0] + card[0]) // 2
    inner_left = (card[0] + button[0]) // 2
    top, bottom = card[1] + (card[3] - card[1]) // 3, card[3] - (card[3] - card[1]) // 3
    page_rgb = surface("page", (left, top, left + 2, bottom), "background")
    card_rgb = surface("welcome_card", (inner_left, top, inner_left + 2, bottom), "card")
    button_rgb = surface("primary_button", button, "primary")
    nav_rgb = surface(nav, bounds(inactive), "card")
    mark("welcome_body", text_node(nodes["home-welcome"], before=button[1]), "card-foreground", 4.5, on=card_rgb)
    mark("primary_button_text", text_node(button_node), "primary-foreground", 4.5, on=button_rgb)
    mark("primary_button_icon", icon_node(button_node), "primary-foreground", 3, on=button_rgb)
    mark("selected_tab_text", text_node(active), "primary", 4.5, on=nav_rgb)
    mark("selected_tab_icon", icon_node(active), "primary", 3)
    mark("more_tab_text", text_node(inactive), "muted-foreground", 4.5, on=nav_rgb)
    mark("more_tab_icon", icon_node(inactive), "muted-foreground", 3, on=nav_rgb)
    separation = {}
    for name, first, second, threshold in (
            ("card_on_page", card_rgb, page_rgb, 1.06), ("navigation_on_page", nav_rgb, page_rgb, 1.06),
            ("primary_on_card", button_rgb, card_rgb, 3)):
        value = contrast(first, second)
        separation[name] = {"contrast": round(value, 3), "minimum": threshold, "max_channel_delta": delta(first, second)}
        if value < threshold:
            failures.append(f"{name} contrast {value:.3f} < {threshold}")
    return {"mode": mode, "logical_size": logical_size, "screenshot_size": image.size, "physical_viewport": viewport,
            "palette": palette, "surfaces": surfaces,
            "ink": marks, "surface_separation": separation, "failures": failures}


def guest_screen(d, out, capture, mode):
    """Start the ordinary App.tsx guest entry and audit the image stored by the matrix capture hook."""
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    d.shell("am", "start", "-S", "-W", "-f", "0x10008000", "-n", d.package + "/com.longbridge.nsh.AppActivity")
    d.choose("id:nav-tab-Home")
    ids = ("home-ready", "home-welcome", "home-browser-login", "nav-tab-Home", "nav-tab-More")
    nodes, _ = capture(d, "guest-home", ids=ids)
    if not ({"navigation-bar", "navigation-rail"} & nodes.keys()):
        raise AssertionError("Guest home has neither the app navigation bar nor its tablet rail")
    data = (out / "guest-home.png").read_bytes()
    image = Image.open(io.BytesIO(data)).convert("RGB")
    logical_size, viewport = screenshot_viewport(d, image.size)
    report = measure_guest(image, nodes, reference_palette(d, mode), mode, logical_size, viewport)
    report.update(png="guest-home.png", xml="guest-home.xml", package=d.package)
    (out / "guest-colors.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    if report["failures"]:
        raise AssertionError(f"{d.serial} {mode}: {'; '.join(report['failures'])}")
    return report
