"""Summarize one cold and eight warm passes from mixed_flow.py JSON or combined logs."""
import argparse
import json
import sys
from pathlib import Path


def summarize(paths):
    passes = [json.loads(line) for path in paths
              for line in path.read_text(encoding="utf-8-sig").splitlines() if line.startswith("{")]
    if [item["cache"] for item in passes] != ["cold"] + ["preserved"] * 8:
        raise ValueError("Expected one cold pass followed by eight warm passes")
    order = list(range(996, 900, -5))
    if any(p["visited"] != order or p["rounds"] != 20 or len(p["sampled_reader_pss_kib"]) != 20 for p in passes):
        raise ValueError("The nine passes did not visit the original 20 works in order")
    warm_pids = {p.get("pid") for p in passes[1:]}
    pids_available = [p.get("pid") is not None for p in passes]
    if (len(warm_pids) != 1 or (any(pids_available) and not all(pids_available))
            or (all(pids_available) and passes[0]["pid"] in warm_pids)):
        raise ValueError("Expected eight warm passes in the same new process")
    warm = passes[1:]
    home = [p["returned_home_10s_pss_kib"] for p in warm]
    native = [p["home_memory_kib"]["after"]["Native Heap"] for p in warm]
    pss_range = max(home[2:5]) - min(home[2:5])
    valid_cards = all(p["incorrect_images"] == 0 and p["max_anchor_drift_px"] <= 4 for p in passes)
    return {
        "completed_visits": sum(p["rounds"] for p in passes),
        "cold_pid": passes[0].get("pid"), "warm_pid": warm[0].get("pid"),
        "pixel_and_anchor_checks_pass": valid_cards,
        "warm_3_5_home_pss_range_kib": pss_range,
        "within_preregistered_4_mib": pss_range <= 4096,
        "warm_6_8_home_pss_range_kib": max(home[-3:]) - min(home[-3:]),
        "warm_1_to_8_home_pss_change_kib": home[-1] - home[0],
        "warm_1_to_8_native_heap_change_kib": native[-1] - native[0],
        "passes": [
            {"group": i, "frames": p["frames"], "p95_ms": p["p95_ms"], "missed": p["missed_deadlines"],
             "over_60hz_frame_budget": p["over_60hz_frame_budget"],
             "reader_peak_kib": max(p["sampled_reader_pss_kib"]),
             "home_kib": p["home_memory_kib"]["after"], "home_objects": p.get("home_objects", {}).get("after"),
             "wrong_images": p["incorrect_images"], "max_anchor_drift_px": p["max_anchor_drift_px"]}
            for i, p in enumerate(passes)
        ],
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", type=Path, nargs="+", help="cold log, then warm logs in acquisition order")
    summary = summarize(parser.parse_args().logs)
    print(json.dumps(summary, indent=2))
    if not (summary["within_preregistered_4_mib"] and summary["pixel_and_anchor_checks_pass"]):
        sys.exit(1)
