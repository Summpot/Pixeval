"""Open a three-page Pixiv manga through the real App.tsx with private file-backed responses."""
import argparse
import io
import json
import os
from pathlib import Path
import uuid
import xml.etree.ElementTree as ET

# Fixture helpers resolve their package constants at import time.
os.environ["PIXEVAL_UI_OFFLINE"] = "1"

from PIL import Image, ImageDraw
from browse_flow import fixture, native_bounds, picture, statuses
from chapter_turns import Device, open_discovery
from home_rail import FIXTURE, fixture_identity
from navigation_shell import check, snapshot
from offline_social import account, recording, without_network
from page_gestures import COLORS, layout, overlay_pixels

WORK = 9007199254740993
ORDERS = ([0, 1, 2, 3], [3, 2, 1, 0], [2, 3, 0, 1])


def manga_fixture(namespace):
    routes = fixture(namespace)
    detail = next(route for route in routes if route["name"] == "selected-detail")
    detail.update(query={"illust_id": str(WORK)}, bearer="offline-access")
    work = detail["replies"][0][1]["illust"]
    work.update(id=WORK, type="manga", title="Online reader sample", page_count=len(ORDERS),
                width=480, height=600, meta_single_page={}, meta_pages=[])
    for number, order in enumerate(ORDERS, 1):
        image = Image.new("RGB", (480, 600))
        draw = ImageDraw.Draw(image)
        for quadrant, color in enumerate(order):
            x, y = quadrant % 2 * 240, quadrant // 2 * 300
            draw.rectangle((x, y, x + 239, y + 299), fill=COLORS[color])
        png = io.BytesIO()
        image.save(png, "PNG")
        path = f"/ui-online-reader/{namespace}/{number}.png"
        url = "https://i.pximg.net" + path
        routes.append({"name": f"online-page-{number}", "method": "GET", "host": "i.pximg.net", "path": path,
                       "replies": [(200, {"fixture_png": list(png.getvalue())})]})
        work["meta_pages"].append({"image_urls": {"medium": url, "original": url}})
    return routes


def check_page(d, out, number, name):
    try:
        layout(d, ORDERS[number - 1])
    except RuntimeError:
        snapshot(d, out, name + "-unexpected-pixels")
        raise
    snapshot(d, out, name, ids=("reader-canvas", "reader-page-picker"), text=f"{number} / 3")


def run(d, apk, output):
    sdk, digest = fixture_identity(d, apk)
    attempt = uuid.uuid4().hex[:12]
    out = output / ("api-" + sdk) / ("online-art-" + attempt)
    out.mkdir(parents=True)
    report = {"api": sdk, "abi": "x86_64", "serial": d.serial, "package": d.package, "apk_sha256": digest,
              "work": str(WORK), "account": "synthetic fixture 42", "source": "private file-backed HTTP responses",
              "page_quadrant_colors": [[COLORS[i] for i in order] for order in ORDERS], "asset_namespace": attempt}
    try:
        with without_network(d) as (uid, guards), recording(d, out / "requests.tsv", manga_fixture(attempt)):
            report.update(uid=uid, network_guards=guards)
            account(d, "Fixture Reader · 42", "offline-refresh")
            open_discovery(d)
            d.choose(f"id:work-card-artwork-{WORK}")
            nodes, _ = snapshot(d, out, "01-detail", ids=("detail-reader",), text=f"ID · {WORK}")
            report["cover"] = picture(d, out, "hero", native_bounds(nodes, "detail-cover", "detail-reader"))
            d.choose("id:detail-reader")
            snapshot(d, out, "01a-online-gallery", text="阅读第 1 页")
            d.choose("阅读第 1 页")
            check_page(d, out, 1, "02-first")
            overlay_pixels(d, out)
            toolbars = {"reader-toolbar-top", "reader-toolbar-bottom"}
            for state in ("shown", "hidden", "restored"):
                nodes = ET.parse(out / f"reader-{state}.xml").iter("node")
                ids = {n.get("resource-id", "").split("/")[-1] for n in nodes if n.get("package") == d.package}
                check(ids & toolbars == (set() if state == "hidden" else toolbars), f"Unexpected {state} toolbars: {ids}")
            d.choose("id:reader-next")
            check_page(d, out, 2, "03-next")
            d.choose("id:reader-previous")
            check_page(d, out, 1, "04-previous")
            d.choose("id:reader-page-picker")
            snapshot(d, out, "05-picker", ids=("pick-page-2", "reader-page-slider"))
            d.choose("id:pick-page-2")
            d.wait("转到第 3 页")
            d.choose("id:reader-pages-apply")
            check_page(d, out, 3, "06-picked")
            d.choose("id:reader-share")
            snapshot(d, out, "07-share-actions", text="分享本页")
            d.shell("input", "keyevent", "4")
            check_page(d, out, 3, "08-share-closed")
            d.choose("id:reader-back")
            snapshot(d, out, "08a-gallery-return", text="阅读第 1 页")
            d.shell("input", "keyevent", "4")
            snapshot(d, out, "09-restored-detail", ids=("detail-reader",), text=f"ID · {WORK}")
            expected = ("selected-detail", "pixels-hero", "online-page-1", "online-page-2", "online-page-3")
            report["responses"] = {name: statuses(d, name) for name in expected}
            check(all("200" in hits for hits in report["responses"].values()), "Missing a required fixed HTTP response")
        report["status"] = "passed"
    except Exception as error:
        report.update(status="failed", error=str(error))
        raise
    finally:
        (out / "result.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        print(out, report["status"], flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--apk", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    run(Device(args.serial, FIXTURE), args.apk, args.output)
