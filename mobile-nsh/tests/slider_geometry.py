"""Measure an Android slider's actual adjustable accessibility node inside its visible track."""
import json
import math
from pathlib import Path
import re
import tempfile
import xml.etree.ElementTree as ET

from chapter_turns import reveal
from navigation_shell import bounds, snapshot


def audit_slider(device, test_id, evidence, name, readout_id=None):
    densities = re.findall(r"(?:Physical|Override) density:\s*(\d+)", device.shell("wm", "density"))
    density = int(densities[-1])
    minimum = math.ceil(44 * density / 160)
    reveal(device, "id:" + test_id)
    with tempfile.TemporaryDirectory() as temporary:
        out = Path(evidence or temporary)
        for _ in range(4):
            snapshot(device, out, name, ids=(test_id,))
            root = ET.parse(out / (name + ".xml")).getroot()
            track = next(node for node in root.iter("node") if node.get("resource-id") == test_id)
            track_box = bounds(track)
            parents = {child: parent for parent in root.iter() for child in parent}
            ancestor = track
            while ancestor in parents and ancestor.get("class") != "android.widget.ScrollView":
                ancestor = parents[ancestor]
            if track_box[3] - track_box[1] >= minimum or ancestor.get("class") != "android.widget.ScrollView":
                break
            # Accessibility clips bounds to the ScrollView. Move only a track at a
            # viewport edge so its full size can be measured independently of clipping.
            left, top, right, bottom = bounds(ancestor)
            if track_box[3] == bottom:
                start, end = .75, .45
            elif track_box[1] == top:
                start, end = .35, .65
            else:
                break
            x = left + (right - left) // 12
            device.shell("input", "swipe", str(x), str(round(top + (bottom - top) * start)),
                         str(x), str(round(top + (bottom - top) * end)), "420")
        adjustable = [node for node in track.iter("node") if node.get("class") == "android.widget.SeekBar"]
        assert len(adjustable) == 1, (test_id, "expected one native adjustable", len(adjustable))
        seek = adjustable[0]
        box = bounds(seek)
        report = {"id": test_id, "density_dpi": density, "required_px": minimum, "track": track_box,
                  "adjustable": box, "width_dp": (box[2] - box[0]) * 160 / density,
                  "height_dp": (box[3] - box[1]) * 160 / density, "label": seek.get("content-desc"),
                  "focusable": seek.get("focusable"), "enabled": seek.get("enabled")}
        if readout_id:
            readout = next((node for node in root.iter("node") if node.get("resource-id") == readout_id), None)
            if readout is None:
                reveal(device, "id:" + readout_id)
                nodes, _ = snapshot(device, out, name + "-value", ids=(readout_id,))
                readout = nodes[readout_id]
            report["displayed_value"] = next((node.get("text") for node in readout.iter("node") if node.get("text")), "")
            assert re.search(r"\d", report["displayed_value"]), report
        (out / (name + ".json")).write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        assert report["label"] and report["focusable"] == "true" and report["enabled"] == "true", report
        assert box[2] - box[0] >= minimum and box[3] - box[1] >= minimum, report
        assert track_box[0] <= box[0] < box[2] <= track_box[2] and track_box[1] <= box[1] < box[3] <= track_box[3], report
        return track_box
