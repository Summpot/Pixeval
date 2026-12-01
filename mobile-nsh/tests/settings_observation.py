"""Read the actual labels of one settings control from its most recent Android tree."""
from functools import cache
import json
from pathlib import Path
import xml.etree.ElementTree as ET

from chapter_turns import reveal


@cache
def labels_for(catalog, key):
    path = Path(__file__).resolve().parents[1] / "locales" / (catalog + ".json")
    return tuple(json.loads(path.read_text(encoding="utf-8"))[key].values())


def raw_labels(device, test_id):
    xml = device.adb("exec-out", "cat", "/data/local/tmp/pixeval-chapter-window.xml")
    root = next((n for n in ET.fromstring(xml).iter("node") if n.get("resource-id") == test_id), None)
    return {value for node in root.iter("node") for value in (node.get("text"), node.get("content-desc"))
            if value} if root is not None else set()


def expect_value(device, test_id, values):
    reveal(device, *values)
    actual = raw_labels(device, test_id)
    assert actual.intersection(values), (test_id, values, sorted(actual))
