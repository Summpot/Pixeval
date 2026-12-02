"""Full-app image and relationship assertions for one configured visual-audit scenario."""

import json
import uuid
import xml.etree.ElementTree as ET

from PIL import Image, ImageStat
from browse_flow import FIRST, PALETTES, fixture, measure_picture, native_bounds, picture, shows_pattern
from guest_visual_audit import icon_node, physical_box
from home_rail import FIXTURE, logical_image, screenshot_viewport
from navigation_shell import bounds, check, snapshot
from offline_social import PACKAGE, account, recording
from quality_geometry import box


def quality_routes(namespace, *, bookmarked, followed):
    routes = fixture(namespace)
    detail = next(route for route in routes if route["name"] == "selected-detail")
    work = detail["replies"][0][1]["illust"]
    work["is_bookmarked"] = bookmarked
    work["user"] = dict(work["user"], is_followed=followed)
    bookmark = next(route for route in routes if route["name"] == "bookmarks")
    bookmark["query"] = {"illust_id": str(FIRST)}
    bookmark["replies"][0][1]["bookmark_detail"]["is_bookmarked"] = bookmarked
    routes.append({"name": "selected-follow", "method": "GET", "host": "app-api.pixiv.net",
                   "path": "/v1/user/follow/detail", "query": {"user_id": str(work["user"]["id"])},
                   "replies": [(200, {"follow_detail": {"is_followed": followed, "restrict": "public"}})]})
    return routes


def rendered_page(d, out, capture, name, assets, *, ids=(), text=None):
    """Wait for decoding, then measure the exact saved screenshot paired with the UI tree."""
    parents = tuple(parent for _, _, parent, _, _ in assets)
    visible = d.wait(*("id:" + parent for parent in parents))
    for palette, image_id, parent, top, bottom in assets:
        box = visible.get("id:" + image_id, visible["id:" + parent])
        picture(d, out, palette, box, top, bottom)
    nodes, _ = capture(d, name, ids=(*parents, *ids), text=text)
    image = logical_image(d, (out / (name + ".png")).read_bytes())
    measurements = {}
    for palette, image_id, parent, top, bottom in assets:
        box = native_bounds(nodes, image_id, parent)
        result = measure_picture(image, palette, box, top, bottom)
        check(shows_pattern(result), f"{name}: the captured {palette} image did not match its fixture: {result}")
        measurements[palette] = result
    return nodes, measurements


def grid_icons(image, nodes, logical_size, viewport):
    """Measure native SVG glyph bounds in the same raw screenshot as the fixed grid."""
    measurements = {}
    for tab in ("Home", "WorkRecommended", "Search", "Download", "More"):
        node = nodes["nav-tab-" + tab]
        box = bounds(icon_node(node))
        area = physical_box(box, logical_size, viewport)
        left, top, right, bottom = area
        check(0 <= left < right <= image.width and 0 <= top < bottom <= image.height,
              f"{tab}: icon {area} is outside screenshot {image.size}")
        variances = ImageStat.Stat(image.crop(area)).var
        measurements[tab] = {"bounds": box, "physical_bounds": area,
                             "channel_variances": variances,
                             "minimum_max_channel_variance": 400}
    return measurements


def scroll_into_pane(d, test_ids, pane, minimum_height=1, minimum_width=1, *, gutter=False):
    """Scroll inside the list or detail pane, including the two-column tablet layout."""
    left, top, right, bottom = pane
    # The search form has 16dp horizontal padding. Start in this ScrollView's
    # gutter so the horizontal segmented controls cannot take the vertical swipe.
    x = str(left + 12 if gutter else (left + right) // 2)
    start, end = (str(int(top + (bottom - top) * f)) for f in (.71, .39))
    for attempt in range(12):
        screen = d.screen()
        if all(key in screen and screen[key][3] - screen[key][1] >= minimum_height
               and screen[key][2] - screen[key][0] >= minimum_width for key in test_ids):
            return
        if attempt < 11:
            d.shell("input", "swipe", x, start, x, end, "350")
    raise AssertionError(f"Could not reveal {test_ids} in pane {pane}: {list(screen)}")


def detail_relations(d, out, nodes, *, bookmarked, followed):
    expected = {"relation-follow": followed, "relation-bookmark": bookmarked}
    pane = bounds(nodes["detail-content"])
    original_cover = bounds(nodes["detail-reader"])
    states = {}
    for key, selected in expected.items():
        rect = box(nodes[key]) if key in nodes else (0, 0, 0, 0)
        # The matrix runs at 160dpi. A zero/clipped accessibility rectangle
        # is not an actionable target, even if Android reported its selected bit.
        if rect[2] - rect[0] < 44 or rect[3] - rect[1] < 44:
            scroll_into_pane(d, ("id:" + key,), pane, 44, 44)
            nodes, _ = snapshot(d, out, key, ids=(key,))
        node = nodes[key]
        state = node.get("selected")
        rect = bounds(node)
        check(rect[2] - rect[0] >= 44 and rect[3] - rect[1] >= 44, f"{key}: clipped native target {rect}")
        check(node.get("content-desc") and node.get("clickable") == "true" and state == str(selected).lower(),
              f"Wrong accessibility state for {key}, expected selected={selected}: {node.attrib}")
        d.tap(rect)
        sheet = key + "-opened"
        snapshot(d, out, sheet, ids=("relation-visibility",))
        d.shell("input", "keyevent", "4")
        closed = key + "-closed"
        nodes, _ = snapshot(d, out, closed, ids=("detail-content", key))
        check(nodes[key].get("selected") == state and "relation-visibility" not in nodes,
              f"{key}: relation editor failed to dismiss with its confirmed state intact")
        states[key] = {"label": node.get("content-desc"), "selected": selected, "bounds": rect,
                       "editor_opened": sheet + ".xml", "editor_closed": closed + ".xml"}
    if "detail-reader" not in nodes or box(nodes["detail-reader"]) != original_cover:
        x = str((pane[0] + pane[2]) // 2)
        top, bottom = pane[1], pane[3]
        for _ in range(12):
            d.shell("input", "swipe", x, str(top + (bottom-top)//3), x, str(bottom - (bottom-top)//5), "380")
            if d.screen().get("id:detail-reader") == original_cover:
                break
        restored, _ = snapshot(d, out, "detail-relations-restored", ids=("detail-content", "detail-reader"))
        check(bounds(restored["detail-reader"]) == original_cover and bounds(restored["detail-content"]) == pane,
              "Relation editor did not return to the original detail scroll position")
    return states


def fixed_screens(d, out, capture):
    """The caller verifies the fixture APK, owns both network guards and sets the device configuration."""
    check(d.package == PACKAGE == FIXTURE, "The visual audit requires the isolated full-app fixture")
    out.mkdir(parents=True, exist_ok=True)
    namespace = uuid.uuid4().hex
    trace = out / "fixed-requests.tsv"
    night = d.shell("cmd", "uimode", "night").rsplit(":", 1)[-1].strip()
    check(night in ("yes", "no"), f"Expected the configured Android night mode, got {night}")
    # Exercise both values of both accessibility states across the two appearances.
    relations = {"bookmarked": night == "no", "followed": night == "yes"}
    report = {"source": "App.tsx with file-backed Pixiv and image responses", "namespace": namespace,
              "package": FIXTURE, "requests": trace.name, "fixture_relations": relations, "images": {}}
    first = f"work-card-artwork-{FIRST}"
    trends = ("search-trend-0", "search-trend-1")
    try:
        with recording(d, trace, quality_routes(namespace, **relations)):
            account(d, "Fixture Reader · 42", "offline-refresh")
            d.choose("id:nav-tab-WorkRecommended")
            grid, images = rendered_page(d, out, capture, "grid",
                [("grid", f"work-cover-artwork-{FIRST}", first, .22, .68)], ids=("online-work-grid",))
            report["images"].update(images)
            with Image.open(out / "grid.png") as captured:
                raw = captured.convert("RGB")
            logical_size, viewport = screenshot_viewport(d, raw.size)
            icons = grid_icons(raw, grid, logical_size, viewport)
            report["grid_icons"] = {"png": "grid.png", "xml": "grid.xml", "logical_size": logical_size,
                                    "physical_viewport": viewport, "measurements": icons}
            for tab, value in icons.items():
                check(max(value["channel_variances"]) >= value["minimum_max_channel_variance"],
                      f"Fixed grid {tab} icon failed the nonblank pixel test: {value}")

            d.choose("id:" + first)
            nodes, images = rendered_page(d, out, capture, "detail",
                [("hero", "detail-cover", "detail-reader", .22, .68)], ids=("detail-content",), text=f"ID · {FIRST}")
            report["images"].update(images)
            report["relations"] = detail_relations(d, out, nodes, **relations)
            d.shell("input", "keyevent", "4")
            d.wait("id:" + first)

            d.choose("id:nav-tab-Search")
            snapshot(d, out, "search-form", ids=("search-words",))
            root = ET.parse(out / "search-form.xml")
            panes = [bounds(node) for node in root.iter("node") if node.get("class") == "android.widget.ScrollView"
                     and any(child.get("resource-id") == "search-words" for child in node.iter("node"))]
            check(panes, "No native scroll pane contains the search field")
            # Each cover uses h-32. A partial first row at the Android 8
            # navigation bar is not the full 128dp image at this matrix's 160dpi.
            scroll_into_pane(d, tuple("id:" + t for t in trends), panes[-1], 128, 44, gutter=True)
            assets = [(f"trend-{i}", f"search-trend-cover-{i}", tab, .04, .15) for i, tab in enumerate(trends)]
            nodes, images = rendered_page(d, out, capture, "trends", assets)
            report["images"].update(images)
            left, right = (bounds(nodes[key]) for key in trends)
            check(left[3] - left[1] >= 128 and right[3] - right[1] >= 128,
                  f"Captured trending cards must expose their full 128dp covers: {left}, {right}")
            check(left[2] <= right[0] and abs(left[1] - right[1]) <= 2, f"Trending images lost their row: {left}, {right}")

        calls = [line.split("\t") for line in trace.read_text().splitlines()]
        for route in ("recommend", "selected-detail", "selected-follow", "bookmarks", "sample-trends", *("pixels-" + key for key in PALETTES)):
            check(any(len(call) == 4 and call[2:] == [route, "200"] for call in calls),
                  f"Missing successful fixture response for {route}")
        report["status"] = "passed"
        return report
    except Exception as error:
        report.update(status="failed", error=str(error))
        raise
    finally:
        (out / "fixed-measurements.json").write_text(json.dumps(report, indent=2, ensure_ascii=False), encoding="utf-8")
