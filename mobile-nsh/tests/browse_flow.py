"""Exercise the full discovery, detail and trending screens with file-backed Pixiv responses."""
import io
import json
import re
import subprocess
import time
import uuid
from contextlib import ExitStack

from PIL import Image, ImageDraw, ImageStat

from chapter_turns import open_discovery, open_search, reveal
from home_rail import fixture_identity, logical_image
from navigation_shell import bounds, check, snapshot
from offline_responses import responses
from offline_social import account, app_file, recording, without_network


PALETTES = {
    "grid": ((19, 179, 135), (66, 84, 218)),
    "hero": ((229, 83, 122), (243, 181, 35)),
    "trend-0": ((27, 175, 218), (205, 55, 166)),
    "trend-1": ((208, 169, 47), (61, 106, 207)),
}
FIRST = 9301
COUNT = 24


def fixture(namespace):
    routes = responses()
    recommendation = next(r for r in routes if r["name"] == "recommend")
    page = recommendation["replies"][0][1]
    template = page["illusts"][0]
    urls = {}
    for name, (base, accent) in PALETTES.items():
        width, height = (640, 440) if name == "hero" else (160, 120)
        image = Image.new("RGB", (width, height), base)
        draw = ImageDraw.Draw(image)
        tile = width // 10
        for y in range(0, height, tile):
            for x in range((y // tile % 2) * tile, width, tile * 2):
                draw.rectangle((x, y, x + tile - 1, y + tile - 1), fill=accent)
        png = io.BytesIO()
        image.save(png, "PNG")
        path = f"/ui-browse/{namespace}/{name}.png"
        urls[name] = "https://i.pximg.net" + path
        routes.append({"name": "pixels-" + name, "method": "GET", "host": "i.pximg.net",
                       "path": path, "replies": [(200, {"fixture_png": list(png.getvalue())})]})
    works = [dict(template, id=i, title=f"Gallery sample {i}", width=640, height=440,
                  image_urls={"medium": urls["grid"], "large": urls["hero"]},
                  page_count=4 if i == FIRST else 1, illust_ai_type=2 if i == FIRST else 0)
             for i in range(FIRST, FIRST + COUNT + 1)]
    works[0]["caption"] = "<p>Sun &amp; rain</p><script>hidden()</script>"
    page["illusts"] = works[:-1]
    next(r for r in routes if r["name"] == "recommend-next")["replies"][1] = (200, {"illusts": works[-1:]})
    routes.insert(0, {"name": "selected-detail", "method": "GET", "host": "app-api.pixiv.net",
                     "path": "/v1/illust/detail", "query": {"illust_id": str(FIRST)},
                     "replies": [(200, {"illust": works[0]})]})
    trends = [{"tag": f"Sample tag {i}", "translated_name": f"Translation {i}",
               "illust": dict(works[i], image_urls={"square_medium": urls[f"trend-{i}"]})}
              for i in range(2)]
    routes.insert(0, {"name": "sample-trends", "method": "GET", "host": "app-api.pixiv.net",
                     "path": "/v1/trending-tags/illust", "replies": [(200, {"trend_tags": trends})]})
    return routes


def measure_picture(image, name, box, top=.22, bottom=.68):
    x, y, right, end = box
    sample = (int(x + (right-x)*.17), int(y + (end-y)*top), int(x + (right-x)*.77), int(y + (end-y)*bottom))
    check(sample[2] > sample[0] and sample[3] > sample[1], f"Empty pixel sample {sample}")
    crop = image.crop(sample)
    colors = crop.getcolors(crop.width * crop.height)
    fractions = [sum(n for n, color in colors if max(abs(a-b) for a, b in zip(color, expected)) <= 8)
                 / (crop.width * crop.height) for expected in PALETTES[name]]
    variance = ImageStat.Stat(crop).var
    return {"bounds": box, "sample": sample, "pattern_rgb": PALETTES[name],
            "fractions": fractions, "channel_variance": variance}


def shows_pattern(measurement):
    return min(measurement["fractions"]) >= .08 and max(measurement["channel_variance"]) >= 400


def picture(d, out, name, box, top=.22, bottom=.68):
    """Wait for the two fixture colors and image variance inside the native image bounds."""
    deadline = time.monotonic() + 25
    while True:
        raw = subprocess.check_output(["adb", "-s", d.serial, "exec-out", "screencap", "-p"], timeout=30)
        (out / (name + "-pixels.png")).write_bytes(raw)
        result = measure_picture(logical_image(d, raw), name, box, top, bottom)
        if shows_pattern(result):
            return result
        if time.monotonic() >= deadline:
            raise AssertionError(f"{name}: fixture color fractions or variance too low: {result}")
        time.sleep(.25)


def statuses(d, route):
    trace = app_file(d, "read", "requests.tsv").decode().splitlines()
    return [row[3] for line in trace if len(row := line.split("\t")) == 4 and row[2] == route]


def swipe(d, box, start, end):
    x, y, right, bottom = box
    # Start over a card, away from the gutter between the two columns.
    column = str(int(x + (right-x) * .30))
    d.shell("input", "swipe", column, str(int(y+(bottom-y)*start)), column, str(int(y+(bottom-y)*end)), "390")


def native_bounds(nodes, image_id, parent_id):
    # Android can merge a decorative image's accessibility node into its interactive parent.
    return bounds(nodes[image_id] if image_id in nodes else nodes[parent_id])


def run(d, apk, output):
    sdk, digest = fixture_identity(d, apk)
    out = output / ("api-" + sdk)
    out.mkdir(parents=True, exist_ok=True)
    namespace = uuid.uuid4().hex[:12]
    first = f"work-card-artwork-{FIRST}"
    last = f"work-card-artwork-{FIRST + COUNT}"
    report = {"api": sdk, "serial": d.serial, "package": d.package, "apk_sha256": digest,
              "source": "App.tsx with file-backed HTTP responses", "asset_namespace": namespace}
    try:
        with ExitStack() as stack:
            for key, value in (("density", "160"), ("size", "390x844")):
                old = re.search(r"Override [^:]+:\s*(\S+)", d.shell("wm", key))
                stack.callback(d.shell, "wm", key, old[1] if old else "reset")
                d.shell("wm", key, value)
            uid, guard = stack.enter_context(without_network(d))
            report.update(uid=uid, network_guards=guard)
            stack.enter_context(recording(d, out / "requests.tsv", fixture(namespace)))
            account(d, "Fixture Reader · 42", "offline-refresh")
            open_discovery(d)
            nodes, _ = snapshot(d, out, "01-grid", ids=(first, "online-work-grid"))
            grid = bounds(nodes["online-work-grid"])
            report["grid"] = picture(d, out, "grid", native_bounds(nodes, f"work-cover-artwork-{FIRST}", first))
            d.choose("id:discover-filter")
            snapshot(d, out, "01a-filter", ids=("work-filter-expression",))
            d.choose("取消")
            d.choose("id:discover-select")
            d.choose("id:" + first)
            selected, _ = snapshot(d, out, "01b-selection", ids=(first, "bulk-review"))
            check(selected[first].get("selected") == "true" and selected["bulk-review"].get("enabled") == "true",
                  "Selecting one work must expose its selected state and enable batch review")
            d.choose("取消多选")
            restored, _ = snapshot(d, out, "01c-pull-start", ids=("discover-select", "online-work-grid", first))
            grid = bounds(restored["online-work-grid"])
            check(bounds(restored[first])[1] - grid[1] in range(0, 9), "Pull-to-refresh requires the top of page one")
            report["pull_viewport"] = grid
            before = statuses(d, "recommend")
            check(before and not statuses(d, "recommend-next"), "The cursor fired before scrolling the long first page")
            swipe(d, grid, .08, .86)
            for _ in range(40):
                refreshed = statuses(d, "recommend")
                if len(refreshed) > len(before):
                    break
                time.sleep(.3)
            check(refreshed == before + ["200"], f"One pull must refresh exactly once: {before}, {refreshed}")
            report["pull_to_refresh"] = {"before": before, "after": refreshed}
            d.choose("id:" + first)
            nodes, _ = snapshot(d, out, "02-detail", ids=("detail-reader",), text=f"ID · {FIRST}")
            report["hero"] = picture(d, out, "hero", native_bounds(nodes, "detail-cover", "detail-reader"))
            reveal(d, "Sun & rain")
            _, detail_text = snapshot(d, out, "02a-caption", text="Sun & rain")
            check(not any("hidden()" in s or "&amp;" in s for s in detail_text),
                  "The visible artwork caption contains markup or script contents")
            d.shell("input", "keyevent", "4")
            d.wait("id:" + first)
            open_search(d)
            reveal(d, "id:search-trend-0")
            nodes, _ = snapshot(d, out, "03-trends", ids=("search-trend-0", "search-trend-1"))
            boxes = [native_bounds(nodes, f"search-trend-cover-{i}", f"search-trend-{i}") for i in range(2)]
            check(boxes[0][2] <= boxes[1][0] and abs(boxes[0][1]-boxes[1][1]) <= 2,
                  f"Trending cards must share one row: {boxes}")
            for i, box in enumerate(boxes):
                report[f"trend-{i}"] = picture(d, out, f"trend-{i}", box, .04, .15)
            open_discovery(d)
            grid = d.wait("id:online-work-grid")["id:online-work-grid"]
            check(not statuses(d, "recommend-next"), "Cursor must wait for scrolling")
            for _ in range(24):
                swipe(d, grid, .82, .20)
                time.sleep(.25)
                if statuses(d, "recommend-next"):
                    break
            nodes, _ = snapshot(d, out, "04-denied", ids=("discover-retry",))
            retained = [key for key in nodes if key.startswith("work-card-artwork-")]
            check(retained and last not in retained and statuses(d, "recommend-next") == ["403"],
                  f"First-page cards missing or denied cursor retried without input: {retained}")
            d.choose("id:discover-retry")
            for _ in range(8):
                screen = d.screen()
                if "id:" + last in screen:
                    break
                swipe(d, grid, .82, .20)
            snapshot(d, out, "05-appended", ids=(last,))
            report["cursor"] = statuses(d, "recommend-next")
            report["retained_after_denial"] = sorted(retained)
            check(report["cursor"] == ["403", "200"], f"Unexpected cursor requests {report['cursor']}")
            for label in ("selected-detail", "sample-trends", *["pixels-"+name for name in PALETTES]):
                check("200" in statuses(d, label), f"The expected file response was not fetched: {label}")
            report["status"] = "passed"
    except Exception as error:
        report.update(status="failed", error=str(error))
        raise
    finally:
        (out / "measurements.json").write_text(json.dumps(report, indent=2)+"\n", encoding="utf-8")
    print(json.dumps(report), flush=True)
