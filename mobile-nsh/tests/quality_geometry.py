"""Audit Android's visible native controls, resolving clipped scroll edges on the device."""
from collections import defaultdict
from dataclasses import dataclass
from itertools import combinations
import json
import math
from pathlib import Path
import re
from statistics import median
import xml.etree.ElementTree as ET


def box(node):
    match = re.fullmatch(r"\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]", node.get("bounds", ""))
    if not match:
        raise AssertionError(f"Invalid Android bounds: {node.attrib}")
    return tuple(map(int, match.groups()))


def size(rect, axis):
    return rect[axis + 2] - rect[axis]


def axis_for(node):
    if node.get("scrollable") != "true":
        return None
    name = node.get("class", "").split(".")[-1]
    if name == "HorizontalScrollView":
        return 0
    return 1 if name in ("ScrollView", "ListView") else None


@dataclass
class Control:
    identity: str
    bounds: tuple
    label: str
    role: str
    group: str
    ancestors: tuple
    scrolls: tuple
    empty_at_edge: tuple | None


class Tree:
    def __init__(self, path, package, viewport):
        self.controls = {}
        self.scrolls = {}
        self.issues = []
        self.visible_nodes = 0
        self.tabs = {}
        self.navigation = {}
        self._seen = defaultdict(int)
        root = ET.parse(path).getroot()
        for index, child in enumerate(root):
            self._visit(child, package, viewport, (), str(index), "", ())
        if not self.controls:
            self.issues.append(f"No clickable native controls for {package}")

    def _visit(self, node, package, viewport, ids, path, group, scrolls, empty_at_edge=None):
        if node.get("visible-to-user") == "false":
            return
        rect = box(node)
        role = node.get("class", "").split(".")[-1]
        native_id = node.get("resource-id") or ""
        label = node.get("content-desc") or node.get("text") or ""
        in_app = node.get("package") == package
        if native_id:
            ids = (*ids, native_id)
            path = ""
        if size(rect, 0) < 0 or size(rect, 1) < 0 or not (0 <= rect[0] <= rect[2] <= viewport[0]
                and 0 <= rect[1] <= rect[3] <= viewport[1]):
            self.issues.append(f"{role} {native_id or label!r} outside {viewport}: {rect}")
        if size(rect, 0) > 0 and size(rect, 1) > 0:
            self.visible_nodes += 1
        if in_app and native_id in ("navigation-bar", "navigation-rail"):
            self.navigation[native_id] = rect
        region = axis_for(node)
        if in_app and region is not None:
            key = f"{'/'.join(ids)}:{role}@{path}"
            self.scrolls[key] = (region, rect)
            scrolls = (key, *scrolls)
            empty_at_edge = None
        elif scrolls and size(rect, 0) > 0 and size(rect, 1) > 0:
            # API 26 emits [0,0][0,0] for an offscreen child when only its
            # parent's padding is visible. The nearest nonempty ancestor must
            # actually meet one edge of this scroll area to attribute the
            # sentinel to scrolling. The child still needs proof on both axes.
            scroll = scrolls[0]
            axis, region_box = self.scrolls[scroll]
            leading = abs(rect[axis] - region_box[axis]) <= 1
            trailing = abs(rect[axis+2] - region_box[axis+2]) <= 1
            empty_at_edge = (scroll, 1 if leading else -1) if leading != trailing else None
        if in_app and node.get("clickable") == "true":
            # Labels distinguish untagged siblings, the nearest ids distinguish
            # repeated actions on different virtualized cards. A native child
            # of a testID wrapper (MenuButton, Input, Slider) keeps its own box.
            anchor = "/".join(ids) + ":" + role
            if not native_id:
                anchor += ":" + (label or path)
            self._seen[anchor] += 1
            key = f"{anchor}#{self._seen[anchor]}"
            self.controls[key] = Control(key, rect, label, role, group, ids, scrolls,
                                         empty_at_edge if rect == (0, 0, 0, 0) else None)
            group = key
            if native_id.startswith("nav-tab-"):
                self.tabs[native_id] = rect
        for index, child in enumerate(node):
            self._visit(child, package, viewport, ids, f"{path}/{index}", group, scrolls, empty_at_edge)

    def clipped_by(self, control, axis):
        if control.bounds == (0, 0, 0, 0):
            return None
        for key in control.scrolls:
            scroll_axis, region = self.scrolls[key]
            if axis != scroll_axis:
                continue
            if abs(control.bounds[axis] - region[axis]) <= 1:
                return key, 1  # swipe toward the high end to reveal the leading edge
            if abs(control.bounds[axis + 2] - region[axis + 2]) <= 1:
                return key, -1
        return None


def reading_overlay(a, b):
    # The image reader explicitly draws controls over its tap-to-toggle canvas.
    toolbars = {"reader-toolbar-top", "reader-toolbar-bottom"}
    return (("reader-canvas" in a.ancestors and toolbars.intersection(b.ancestors)) or
            ("reader-canvas" in b.ancestors and toolbars.intersection(a.ancestors)))


def audit_tree(tree, minimum, viewport, edge, *, primary):
    errors = list(tree.issues)
    pending = defaultdict(set)
    groups = defaultdict(list)
    overlays = []
    for control in tree.controls.values():
        groups[control.group].append(control)
        if control.empty_at_edge:
            if primary:
                pending[control.empty_at_edge].add(control.identity)
            continue
        for axis in (0, 1):
            if size(control.bounds, axis) >= minimum:
                continue
            clipped = tree.clipped_by(control, axis)
            if clipped:
                if primary:
                    pending[clipped].add(control.identity)
            else:
                errors.append(f"{control.identity}: {control.bounds}, {'height' if axis else 'width'} below {minimum}px")
    for siblings in groups.values():
        for a, b in combinations(siblings, 2):
            if all(min(a.bounds[k+2], b.bounds[k+2]) > max(a.bounds[k], b.bounds[k]) for k in (0, 1)):
                if reading_overlay(a, b):
                    overlays.append([a.identity, b.identity])
                else:
                    errors.append(f"Overlapping native controls {a.identity} {a.bounds} and {b.identity} {b.bounds}")
    if tree.navigation or tree.tabs:
        # The audit's tablet is 1024x768; both phone sizes use a bottom bar.
        # Check the exposed native layout identity as well as the positions.
        tablet = viewport[0] > viewport[1]
        expected = "navigation-rail" if tablet else "navigation-bar"
        if set(tree.navigation) != {expected} or len(tree.tabs) < 2 or "nav-tab-More" not in tree.tabs:
            errors.append(f"Expected {expected} and its tabs, found {tree.navigation} {tree.tabs}")
        elif tablet:
            rail = tree.navigation[expected]
            if rail[0] > edge or rail[2] >= viewport[0] / 3 or any(rect[2] > rail[2] for rect in tree.tabs.values()):
                errors.append(f"Tablet tabs must occupy the left rail: {rail} {tree.tabs}")
        else:
            tabs = list(tree.tabs.values())
            if min(r[0] for r in tabs) < edge or viewport[0] - max(r[2] for r in tabs) < edge:
                errors.append(f"Bottom tabs need {edge}px edge clearance: {tree.tabs}")
    return errors, pending, overlays


def members(tree, region):
    return {key: target.bounds for key, target in tree.controls.items() if region in target.scrolls}


def same_view(original, current):
    return all(key in current and all(abs(a-b) <= 1 for a,b in zip(rect, current[key]))
               for key, rect in original.items())


def scroll_by(device, region, axis, offset, density):
    length = size(region, axis)
    center = [(region[0]+region[2])//2, (region[1]+region[3])//2]
    distance = min(abs(round(offset)), max(1, int(length*.64)))
    if not distance:
        raise AssertionError(f"No measurable scroll displacement in {region}")
    delta = distance if offset > 0 else -distance
    start, end = center.copy(), center.copy()
    start[axis] -= delta//2
    end[axis] = start[axis] + delta
    # Stay below the Android fling threshold, especially when restoring a
    # previously scrolled view. Avoid side-edge back gestures on narrow rails.
    duration = max(380, min(5000, round(1000*distance/(38*density/160))))
    device.shell("input", "swipe", *map(str, (*start, *end, duration)))


def audit_geometry(d, out, name, original_nodes, capture_raw):
    """Check the initial visible targets and save the observations proving scroll-edge sizes."""
    # The caller's original_nodes indexes testIDs. Read the matching raw XML
    # as well, since native buttons and EditTexts often live under those IDs.
    out = Path(out)
    viewport = d.input_size()
    density = int(re.findall(r"(?:Physical|Override) density:\s*(\d+)", d.shell("wm", "density"))[-1])
    minimum = math.ceil(44*density/160)
    edge = math.ceil(4*density/160)
    original = Tree(out/(name + ".xml"), d.package, viewport)
    errors, pending, overlays = audit_tree(original, minimum, viewport, edge, primary=True)
    report = {"source": name + ".xml", "viewport": viewport, "density_dpi": density, "minimum_px": minimum,
              "visible_nodes": original.visible_nodes, "navigation": original.navigation, "tabs": original.tabs,
              "intentional_canvas_overlays": overlays,
              "controls": {k: {"bounds": v.bounds, "label": v.label, "role": v.role}
                           for k,v in original.controls.items()}, "rechecks": [], "errors": errors}
    serial = 0

    def capture(reason):
        nonlocal serial
        serial += 1
        label = f"{name}-geometry-{serial:02d}-{reason}"
        capture_raw(d, label)
        observed = Tree(out/(label + ".xml"), d.package, viewport)
        issues, _, _ = audit_tree(observed, minimum, viewport, edge, primary=False)
        errors.extend(f"{label}: {issue}" for issue in issues)
        return label, observed

    def restore(region, axis, moved, current, record):
        base = members(original, region)
        # Common items of identical size yield the exact displacement even
        # when edge items are clipped or the native list recycles other rows.
        slop = max(2, round(8*density/160))
        for _ in range(6):
            now = members(current, region)
            if same_view(base, now):
                record["restored"] = True
                return
            shifts = [rect[axis]-now[key][axis] for key, rect in base.items()
                      if key in now and size(rect, axis) == size(now[key], axis)]
            shift = median(shifts) if shifts else -moved
            if not shift:
                shift = -moved
            region_box = original.scrolls[region][1]
            scroll_by(d, region_box, axis, shift + math.copysign(slop, shift), density)
            label, current = capture("restore")
            record["restore_snapshots"].append(label)
        if not same_view(base, members(current, region)):
            raise AssertionError(f"Could not restore original scroll anchors in {region}")
        record["restored"] = True

    try:
        for (region, direction), targets in pending.items():
            axis, region_box = original.scrolls[region]
            record = {"region": region, "axis": axis, "original_targets": sorted(targets),
                      "proofs": {}, "restore_snapshots": [], "restored": False}
            report["rechecks"].append(record)
            # Most edges need one gesture. On a short virtualized row a large
            # gesture may move past it, so retry with a smaller displacement.
            for fraction in (.32, .14, .5):
                moved = direction * max(round(minimum*.8), round(size(region_box, axis)*fraction))
                current = None
                try:
                    scroll_by(d, region_box, axis, moved, density)
                    label, current = capture("reveal")
                    for key in sorted(targets):
                        item = current.controls.get(key)
                        if not item:
                            continue
                        axes = (0, 1) if original.controls[key].empty_at_edge else (axis,)
                        undersized = [index for index in axes if size(item.bounds, index) < minimum]
                        if not undersized:
                            record["proofs"][key] = {"source": label + ".xml", "bounds": item.bounds,
                                                    "measured_axes": axes}
                        elif not item.empty_at_edge and any(not current.clipped_by(item, i) for i in undersized):
                            errors.append(f"{key}: fully exposed {item.bounds} in {label}, below {minimum}px")
                            record["proofs"][key] = {"source": label + ".xml", "bounds": item.bounds, "undersized": True}
                finally:
                    if current is None:
                        _, current = capture("recover")
                    restore(region, axis, moved, current, record)
                if targets.issubset(record["proofs"]):
                    break
            unresolved = targets.difference(record["proofs"])
            if unresolved:
                errors.append(f"{region}: no full native bounds for {sorted(unresolved)}")
    except Exception as exc:
        errors.append(str(exc))
    report["passed"] = not errors
    (out/(name + "-geometry.json")).write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    if errors:
        raise AssertionError(f"{name}: {len(errors)} geometry errors. {errors[0]}")
    return report
