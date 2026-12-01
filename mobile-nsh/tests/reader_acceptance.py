"""Run one Phase 4 Android test and retain its actual package, command, output and result."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

NORMAL = "io.github.pixeval.tests.uicandidate"
TESTS = Path(__file__).resolve().parent
CASES = ("canvas", "chapters", "text-scale", "talkback", "ugoira", "comments", "online-novel")


def command(case, serial, out):
    filename, flags = {
        "canvas": ("page_gestures.py", ["--evidence", out]),
        "chapters": ("chapter_turns.py", ["--evidence", out]),
        "text-scale": ("text_scale.py", ["--reader-controls", "--evidence", out]),
        "talkback": ("talkback.py", ["--reader", "--evidence", out]),
        "ugoira": ("ugoira_large.py", ["--check-errors", "--out", out]),
        "comments": ("offline_social.py", [out / "requests.tsv", "--media"]),
        "online-novel": ("offline_social.py", [out / "requests.tsv", "--novels"]),
    }[case]
    return [sys.executable, "-u", str(TESTS / filename), serial, *map(str, flags)]


def run(serial, case, apk, output):
    fixed = case in ("comments", "online-novel")
    # The existing ADB scripts resolve their package constants at import time.
    os.environ["PIXEVAL_ANDROID_PACKAGE"] = NORMAL
    os.environ["PIXEVAL_UI_OFFLINE"] = "1" if fixed else "0"
    from chapter_turns import Device
    from home_rail import FIXTURE, fixture_identity
    from navigation_shell import candidate_identity
    from offline_social import blocked_uids
    package = FIXTURE if fixed else NORMAL
    device = Device(serial, package)
    if fixed:
        sdk, digest = fixture_identity(device, apk)
        identity = {"api": sdk, "sha256": digest, "package": package, "serial": serial}
    else:
        identity = candidate_identity(device, apk)
    path = output / ("api-" + identity["api"])
    out = path / case
    attempt = 1
    while out.exists():
        attempt += 1
        out = path / (case + "-attempt-" + str(attempt))
    out.mkdir(parents=True)
    args = command(case, serial, out)
    report = {**identity, "source": "local file-backed service" if fixed else "normal app with local files",
              "case": case, "command": args, "cwd": str(Path.cwd()), "attempt": attempt}
    report["script_sha256"] = hashlib.sha256(Path(args[2]).read_bytes()).hexdigest()
    report["test_checkout"] = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=TESTS, text=True).strip()
    started = time.monotonic()
    try:
        with blocked_uids(device, [package]) as blocked:
            report["uid"], report["network_guards"] = blocked[package]
            with (out / "run.log").open("w", encoding="utf-8") as log:
                result = subprocess.run(args, stdout=log, stderr=subprocess.STDOUT,
                                        env={**os.environ, "PYTHONUTF8": "1", "PYTHONIOENCODING": "utf-8"})
            result.check_returncode()
        report["status"] = "passed"
    except Exception as error:
        report.update(status="failed", error=str(error))
        raise
    finally:
        report["seconds"] = round(time.monotonic() - started, 2)
        (out / "result.json").write_text(json.dumps(report, indent=2)+"\n", encoding="utf-8")
        print(case, serial, report.get("status"), out, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("case", choices=CASES)
    parser.add_argument("--apk", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    run(args.serial, args.case, args.apk, args.output.resolve())
