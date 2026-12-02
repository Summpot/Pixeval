"""Full-app image and relationship assertions for one configured visual-audit scenario."""

import json
import uuid

from browse_flow import FIRST, PALETTES, fixture, measure_picture, native_bounds, picture, shows_pattern
from home_rail import FIXTURE, logical_image
from navigation_shell import bounds, check, snapshot
from offline_social import PACKAGE, account, recording


def quality_routes(namespace, *, bookmarked, followed):
    routes = fixture(namespace)
    detail = next(route for route in routes if route["name"] == "selected-detail")
    work = detail["replies"][0][1]["illust"]
    work["is_bookmarked"] = bookmarked
    work["user"] = dict(work["user"], is_followed=followed)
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


def scroll_into_pane(d, test_ids, pane, minimum_height=1):
    """Scroll inside the list or detail pane, including the two-column tablet layout."""
    left, top, right, bottom = pane
    x = str((left + right) // 2)
    start, end = (str(int(top + (bottom - top) * f)) for f in (.71, .39))
    for attempt in range(12):
        screen = d.screen()
        if all(key in screen and screen[key][3] - screen[key][1] >= minimum_height for key in test_ids):
            return
        if attempt < 11:
            d.shell("input", "swipe", x, start, x, end, "350")
    raise AssertionError(f"Could not reveal {test_ids} in pane {pane}: {list(screen)}")


def detail_relations(d, out, nodes, *, bookmarked, followed):
    expected = {"relation-follow": followed, "relation-bookmark": bookmarked}
    pane = bounds(nodes["detail-content"])
    states = {}
    for key, selected in expected.items():
        if key not in nodes:
            scroll_into_pane(d, ("id:" + key,), pane)
            nodes, _ = snapshot(d, out, key, ids=(key,))
        node = nodes[key]
        state = node.get("selected")
        check(node.get("content-desc") and node.get("clickable") == "true" and state == str(selected).lower(),
              f"Wrong accessibility state for {key}, expected selected={selected}: {node.attrib}")
        states[key] = {"label": node.get("content-desc"), "selected": selected, "bounds": bounds(node)}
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
            _, images = rendered_page(d, out, capture, "grid",
                [("grid", f"work-cover-artwork-{FIRST}", first, .22, .68)], ids=("online-work-grid",))
            report["images"].update(images)

            d.choose("id:" + first)
            nodes, images = rendered_page(d, out, capture, "detail",
                [("hero", "detail-cover", "detail-reader", .22, .68)], ids=("detail-content",), text=f"ID · {FIRST}")
            report["images"].update(images)
            report["relations"] = detail_relations(d, out, nodes, **relations)
            d.shell("input", "keyevent", "4")
            d.wait("id:" + first)

            d.choose("id:nav-tab-Search")
            words = d.wait("id:search-words")["id:search-words"]
            height = d.input_size()[1]
            # The search form is the left pane on tablets. Its field identifies the scroll column.
            scroll_into_pane(d, tuple("id:" + t for t in trends), (words[0], words[1], words[2], height), 120)
            assets = [(f"trend-{i}", f"search-trend-cover-{i}", tab, .04, .15) for i, tab in enumerate(trends)]
            nodes, images = rendered_page(d, out, capture, "trends", assets)
            report["images"].update(images)
            left, right = (bounds(nodes[key]) for key in trends)
            check(left[2] <= right[0] and abs(left[1] - right[1]) <= 2, f"Trending images lost their row: {left}, {right}")

        calls = [line.split("\t") for line in trace.read_text().splitlines()]
        for route in ("recommend", "selected-detail", "sample-trends", *("pixels-" + key for key in PALETTES)):
            check(any(len(call) == 4 and call[2:] == [route, "200"] for call in calls),
                  f"Missing successful fixture response for {route}")
        report["status"] = "passed"
        return report
    except Exception as error:
        report.update(status="failed", error=str(error))
        raise
    finally:
        (out / "fixed-measurements.json").write_text(json.dumps(report, indent=2, ensure_ascii=False), encoding="utf-8")
