"""Capture the actual Android tab semantics and touch bounds on Help and About."""

import json
import re
import time
from itertools import combinations

from navigation_shell import bounds, snapshot


def capture_sections(device, directory, prefix, sections, active, *, tag=None):
    if directory is None:
        return
    directory.mkdir(parents=True, exist_ok=True)
    ids = [prefix + section for section in sections]
    filename = prefix + active + ("-" + tag if tag else "")
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline:
        nodes, _ = snapshot(device, directory, filename, ids=ids)
        selected = [key for key in ids if nodes[key].get("selected") == "true"]
        if selected == [prefix + active] and all(nodes[key].get("enabled") == "true" for key in ids):
            break
    else:
        raise AssertionError((filename, selected))

    density = int(re.findall(r"(?:Physical|Override) density:\s*(\d+)", device.shell("wm", "density"))[-1])
    minimum = round(44 * density / 160)
    boxes = {key: bounds(nodes[key]) for key in ids}
    for key, (x, y, right, bottom) in boxes.items():
        node = nodes[key]
        assert node.get("content-desc") and node.get("clickable") == "true", (key, node.attrib)
        assert min(right - x, bottom - y) >= minimum - 1, (key, boxes[key], density)
    for a, b in combinations(boxes, 2):
        x, y, r, s = boxes[a]
        left, top, right, bottom = boxes[b]
        assert r <= left or right <= x or s <= top or bottom <= y, (a, b, boxes)
    proof = {"selected": selected[0], "density": density, "touch_bounds": boxes}
    (directory / (filename + ".json")).write_text(json.dumps(proof, indent=2), encoding="utf-8")
