"""Measure the ordinary guest palette and selected Search tab across Android mode changes."""
import argparse
from datetime import datetime, timezone
import json
import os
from pathlib import Path

from PIL import Image
from chapter_turns import Device, open_search
from guest_visual_audit import delta, guest_screen, physical_box
from home_rail import screenshot_viewport
from navigation_shell import bounds, snapshot


def check(d, evidence=None):
    assert d.serial.startswith("emulator-") and d.shell("getprop", "ro.kernel.qemu") == "1"
    original = d.shell("cmd", "uimode", "night").split(":")[-1].strip()
    assert original in {"no", "yes", "auto"}, original
    stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S%fZ")
    out = Path(evidence or os.environ.get("PIXEVAL_UI_EVIDENCE") or
               (Path(__file__).resolve().parents[1] / ".nsh/reports/system-theme" / d.serial / stamp))
    out.mkdir(parents=True, exist_ok=True)
    sdk = int(d.shell("getprop", "ro.build.version.sdk"))
    proof = {"serial": d.serial, "api": sdk, "package": d.package, "original_night_mode": original,
             "palette_source": "Android system colors" if sdk >= 31 else "bundled theme", "observations": []}
    try:
        for step, (mode, night) in enumerate((("light", "no"), ("dark", "yes"), ("light", "no")), 1):
            directory = out / f"{step}-{mode}"
            directory.mkdir(exist_ok=True)
            d.shell("cmd", "uimode", "night", night)

            def capture(device, name, **options):
                return snapshot(device, directory, name, **options)

            home = guest_screen(d, directory, capture, mode)
            open_search(d)
            nodes, _ = capture(d, "selected-search", ids=["nav-tab-Search"])
            selected = nodes["nav-tab-Search"]
            assert selected.get("selected") == "true", "Search must be the selected top-level tab"
            with Image.open(directory / "selected-search.png") as captured:
                image = captured.convert("RGB")
            logical_size, viewport = screenshot_viewport(d, image.size)
            area = physical_box(bounds(selected), logical_size, viewport)
            region = image.crop(area)
            colors = region.getcolors(region.width * region.height)
            background = max(colors)[1]
            expected = home["palette"]["primary"]["rgb"]
            ink_count = sum(n for n, rgb in colors if delta(rgb, expected) <= 12)
            nav = home["surfaces"].get("navigation-bar", home["surfaces"].get("navigation-rail"))
            assert delta(background, nav["rgb"]) <= 4 and ink_count >= 8, (mode, background, expected, ink_count)
            sample = {"mode": mode, "guest_report": f"{step}-{mode}/guest-colors.json",
                      "page": home["surfaces"]["page"]["rgb"], "card": home["surfaces"]["welcome_card"]["rgb"],
                      "primary": home["surfaces"]["primary_button"]["rgb"], "navigation": nav["rgb"],
                      "search_bounds": bounds(selected), "search_physical_bounds": area, "search_background": background,
                      "search_expected_ink": expected, "search_matching_pixels": ink_count}
            proof["observations"].append(sample)
            print(d.serial, mode, "page", sample["page"], "card", sample["card"], "primary", sample["primary"],
                  "navigation", sample["navigation"], "selected Search ink pixels", ink_count, flush=True)
        initial, dark, restored = proof["observations"]
        for key in ("page", "card", "primary", "navigation"):
            assert delta(initial[key], dark[key]) >= 12, f"{key} did not change in dark mode"
            assert delta(initial[key], restored[key]) <= 4, f"{key} did not return to its initial light paint"
        proof["status"] = "passed"
    except Exception as error:
        proof.update(status="failed", error=str(error))
        raise
    finally:
        try:
            d.shell("cmd", "uimode", "night", original)
            restored_mode = d.shell("cmd", "uimode", "night").split(":")[-1].strip()
            proof["restored_night_mode"] = restored_mode
            if restored_mode != original:
                raise RuntimeError(f"Android night mode restored to {restored_mode!r}, expected {original!r}")
        except Exception as error:
            proof.update(status="failed", restoration_error=str(error))
            raise
        finally:
            (out / "system-theme.json").write_text(json.dumps(proof, indent=2) + "\n", encoding="utf-8")
    return proof


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--evidence", type=Path, help="save the pixel samples, native trees and screenshots for each mode")
    args = parser.parse_args()
    check(Device(args.serial), args.evidence)
