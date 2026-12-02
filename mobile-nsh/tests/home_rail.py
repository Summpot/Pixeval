"""Verify a signed-in home artwork rail using the real UI and the isolated file-response transport."""

import argparse
import hashlib
import io
import json
from pathlib import Path
import re
import subprocess
import time
import uuid
from zipfile import ZipFile

from PIL import Image, ImageDraw

from chapter_turns import Device, reveal
from navigation_shell import check, snapshot
from offline_responses import responses
from offline_social import PACKAGE, account, recording, without_network


FIXTURE = "io.github.pixeval.tests.uioffline"
IDS = list(range(8801, 8807))
COLORS = ((19, 179, 135), (229, 83, 122), (66, 84, 218), (243, 181, 35), (164, 61, 207), (62, 183, 223))


def cards(run_id):
    routes = responses()
    recommendation = next(row for row in routes if row["name"] == "recommend")
    works = []
    template = recommendation["replies"][0][1]["illusts"][0]
    for i, work_id in enumerate(IDS):
        path = f"/ui-home/{run_id}/{work_id}.png"
        url = "https://i.pximg.net" + path
        work = dict(template, id=work_id, title=f"Rail sample {work_id}", width=144, height=112,
                    image_urls={"square_medium": url, "medium": url})
        works.append(work)
        img = Image.new("RGB", (144, 112), COLORS[i])
        pen = ImageDraw.Draw(img)
        for y in range(0, 112, 16):
            for x in range((y//16 % 2)*16, 144, 32):
                pen.rectangle((x, y, x+15, y+15), fill=COLORS[(i+2) % len(COLORS)])
        png = io.BytesIO()
        img.save(png, "PNG")
        routes.append({"name": f"rail-image-{work_id}", "method": "GET", "host": "i.pximg.net",
                       "path": path, "replies": [(200, {"fixture_png": list(png.getvalue())})]})
    recommendation["replies"] = [(200, {"illusts": works})]
    routes.insert(0, {"name": "rail-selected-detail", "method": "GET", "host": "app-api.pixiv.net",
                      "path": "/v1/illust/detail", "query": {"illust_id": str(IDS[-1])},
                      "replies": [(200, {"illust": works[-1]})]})
    return routes


def screenshot_viewport(d, image_size):
    logical_size = d.input_size()
    if image_size == logical_size:
        return logical_size, (0, 0, *image_size)
    display = d.shell("dumpsys", "display")
    rect = r"Rect\((-?\d+), (-?\d+) - (-?\d+), (-?\d+)\)"
    viewport = re.search("logicalFrame="+rect+", physicalFrame="+rect, display)
    check(viewport, "Cannot locate the logical/physical display frames")
    lx, ly, lr, lb, px, py, pr, pb = map(int, viewport.groups())
    check((lx, ly) == (0, 0) and (lr, lb) == logical_size and
          0 <= px < pr <= image_size[0] and 0 <= py < pb <= image_size[1],
          "UI and screenshot coordinate spaces could not be mapped")
    return logical_size, (px, py, pr, pb)


def logical_image(d, data):
    image = Image.open(io.BytesIO(data)).convert("RGB")
    size, viewport = screenshot_viewport(d, image.size)
    return image if size == image.size else image.crop(viewport).resize(size)


def sample_tile(d, out, index):
    title = f"Rail sample {IDS[index]}"
    box = d.wait(title)[title]
    until = time.monotonic() + 30
    fractions = []
    while time.monotonic() < until:
        data = subprocess.check_output(["adb", "-s", d.serial, "exec-out", "screencap", "-p"], timeout=30)
        area = logical_image(d, data).crop(box)
        pixels = area.getcolors(area.width * area.height)
        expected = COLORS[index], COLORS[(index+2) % len(COLORS)]
        fractions = [sum(n for n, rgb in pixels if max(abs(a-b) for a,b in zip(color,rgb)) <= 5)
                     / (area.width * area.height) for color in expected]
        (out / f"sample-{IDS[index]}.png").write_bytes(data)
        if min(fractions) >= .08:
            return {"work": IDS[index], "bounds": box, "pattern_rgb": expected, "fractions": fractions}
        time.sleep(.2)
    raise AssertionError(f"{title}: both fixture colors must occupy 8% of the tile, measured {fractions}, bounds {box}")


def fixture_identity(d, apk):
    check(PACKAGE == d.package == FIXTURE, "Set PIXEVAL_UI_OFFLINE=1 and install the isolated file-response APK")
    sdk = d.shell("getprop", "ro.build.version.sdk")
    check(sdk in ("26", "37") and d.shell("getprop", "ro.product.cpu.abi") == "x86_64" and
          d.serial.startswith("emulator-") and d.shell("getprop", "ro.kernel.qemu") == "1",
          "Expected API26/37 x86_64 test emulator")
    path = d.shell("pm", "path", FIXTURE).removeprefix("package:")
    digest = hashlib.sha256(apk.read_bytes()).hexdigest()
    check(path and d.shell("sha256sum", path).split()[0] == digest, "The installed offline APK differs from --apk")
    with ZipFile(apk) as archive:
        lib = archive.read("lib/x86_64/libnsh.so")
        check(all(s in lib for s in (b"No fixture response", b"fixture_png", FIXTURE.encode())),
              "The candidate lacks the isolated offline transport")
    return sdk, digest


def run(d, apk, output):
    sdk, digest = fixture_identity(d, apk)
    out = output / ("api-"+sdk)
    out.mkdir(parents=True, exist_ok=True)
    # New image URLs guarantee the requested bytes cross the real cache/decoder on reruns.
    run_id = uuid.uuid4().hex[:12]
    report = {"source": "file-backed HTTP responses", "package": FIXTURE, "apk_sha256": digest,
              "api": sdk, "serial": d.serial, "asset_namespace": run_id}
    first, last = (f"Rail sample {item}" for item in (IDS[0], IDS[-1]))
    trace = out / "requests.tsv"
    try:
        with without_network(d), recording(d, trace, cards(run_id)):
            account(d, "Fixture Reader · 42", "offline-refresh")
            d.tap(reveal(d, "id:nav-tab-Home"))
            reveal(d, first)
            screen = d.wait(first)
            check(last not in screen, "All six items fit before the horizontal swipe")
            report["first"] = sample_tile(d, out, 0)
            snapshot(d, out, "rail-initial", text=first)
            box = screen[first]
            width, _ = d.input_size()
            y = (box[1]+box[3])//2
            for _ in range(6):
                d.shell("input", "swipe", str(int(width*.84)), str(y), str(int(width*.15)), str(y), "350")
                if last in d.screen():
                    break
            final = d.wait(last)
            check(first not in final, "The horizontal rail did not advance past the first item")
            report["last"] = sample_tile(d, out, -1)
            snapshot(d, out, "rail-scrolled", text=last)
            d.tap(final[last])
            snapshot(d, out, "selected-detail", text=f"ID · {IDS[-1]}")
            d.shell("input", "keyevent", "4")
            d.wait("id:nav-tab-Home", last)
        calls = [line.split("\t") for line in trace.read_text().splitlines() if line]
        successful = {row[2] for row in calls if len(row) == 4 and row[3] == "200"}
        expected = {"recommend", f"rail-image-{IDS[0]}", f"rail-image-{IDS[-1]}", "rail-selected-detail"}
        check(expected <= successful, f"Missing fixture requests: {expected-successful}")
        report["status"] = "passed"
    except Exception as error:
        report.update(status="failed", error=str(error))
        raise
    finally:
        (out / "measurements.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--apk", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    run(Device(args.serial, PACKAGE), args.apk, args.output)
