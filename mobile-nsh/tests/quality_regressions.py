"""Run the six Android app-entry regressions on the two installed, isolated Pixeval APKs.

Use ui_quality_audit.py SERIAL --layer regressions, or run this file directly.
Each case has its own UID guard, command log and immutable attempt directory.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import traceback
from datetime import datetime, timezone

from ui_quality_audit import FIXED, NORMAL, TESTS, now, save


REGRESSIONS = ("work-grid", "system-theme", "navigation-language", "talkback", "chapters", "mixed-flow")
SCRIPTS = {
    "work-grid": "work_grid.py",
    "system-theme": "system_theme.py",
    "navigation-language": "navigation_language.py",
    "talkback": "talkback.py",
    "chapters": "chapter_turns.py",
    "mixed-flow": "mixed_flow.py",
}


def harness_hash():
    # Guard resume against edits to indirect imports, localized labels and the
    # chapter export as well as changes to the individual executable script.
    paths = [*TESTS.glob("*.py"), *TESTS.parent.joinpath("locales").glob("*.json"),
             TESTS / "fixtures/Pixeval-Chapters-75.epub", TESTS.parent / "nsh.json"]
    digest = hashlib.sha256()
    for path in sorted(paths):
        digest.update(path.relative_to(TESTS.parent).as_posix().encode() + b"\0" + path.read_bytes() + b"\0")
    return digest.hexdigest()


def installed_hash(device, identity):
    path = device.shell("pm", "path", device.package).removeprefix("package:")
    if not path.startswith("/data/app/") or "\n" in path:
        raise RuntimeError(f"Expected a single installed candidate APK for {device.package}: {path}")
    actual = device.shell("sha256sum", path).split()[0]
    if device.serial != identity["serial"] or device.package != identity["package"] or actual != identity["sha256"]:
        raise RuntimeError(f"Installed {device.serial} {device.package} {actual} differs from {identity}")
    return actual


def commands(case, serial, apk, out):
    program = SCRIPTS[case]
    if case == "mixed-flow":
        return [
            ("seed", program, [serial, "seed"]),
            ("cold", program, [serial, "cold", "--rounds", "20"]),
            ("warm", program, [serial, "warm", "--rounds", "20", "--passes", "8"]),
            ("summary", "mixed_summary.py", [out / "cold.log", out / "warm.log"]),
        ]
    options = ["--app", "--apk", apk, "--output", out] if case == "work-grid" else ["--evidence", out]
    return [(case, program, [serial, *options])]


def run_step(name, filename, arguments, env, out, record, log):
    script = TESTS / filename
    command = [sys.executable, "-B", "-X", "utf8", "-u", str(script), *map(str, arguments)]
    step = {"name": name, "command": command, "started": now(), "script_sha256": hashlib.sha256(script.read_bytes()).hexdigest(),
            "log": name + ".log"}
    record["steps"].append(step)
    save(out / "result.json", record)
    log.write(json.dumps(command, ensure_ascii=False) + "\n")
    log.flush()
    with (out / step["log"]).open("w", encoding="utf-8", buffering=1) as detail, subprocess.Popen(
        command, cwd=TESTS.parents[1], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        text=True, encoding="utf-8", errors="replace",
    ) as process:
        for line in process.stdout:
            detail.write(line)
            log.write(line)
            log.flush()
        step.update(exit_code=process.wait(), finished=now())
    if name == "summary" and (out / "summary.log").stat().st_size:
        # Keep the measured result even when the preregistered PSS threshold fails.
        try:
            metrics = json.loads((out / "summary.log").read_text(encoding="utf-8"))
        except ValueError:
            metrics = None
        if metrics is not None:
            save(out / "mixed-summary.json", metrics)
            record["metrics"] = metrics
    save(out / "result.json", record)
    if step["exit_code"]:
        raise RuntimeError(f"{name} exited {step['exit_code']}; see {step['log']}")


def verify_metrics(case, out, record):
    if case == "chapters":
        data = json.loads((out / "chapter-metrics.json").read_text(encoding="utf-8"))
        expected_book = hashlib.sha256((TESTS / "fixtures/Pixeval-Chapters-75.epub").read_bytes()).hexdigest()
        if (data["fixture_sha256"] != expected_book or data["cycles"] != 20 or data["chapter_changes"] != 10
                or data["dismissals"] != 10 or len(data["app_pss_kib"]) != 20 or not data["frames"]):
            raise RuntimeError("Incomplete 75-chapter selection/dismissal, frame or PSS measurements")
        record["metrics"] = data
    elif case == "mixed-flow":
        data = record["metrics"]
        if (not data["cold_pid"] or not data["warm_pid"] or data["warm_pid"] == data["cold_pid"]
                or len(data["passes"]) != 9 or data["completed_visits"] != 180):
            raise RuntimeError("Missing independent cold PID, eight same-process warm passes or the 180 visits")


def run_regressions(devices, identities, output, args):
    """Run under the parent's exclusive serial lock and its validated APK identities."""
    from offline_social import blocked_uids

    digest = harness_hash()
    results = {}
    for case in args.regressions or REGRESSIONS:
        source = "fixed" if case == "work-grid" else "guest"
        device, identity = devices[source], identities[source]
        if device.package != (FIXED if source == "fixed" else NORMAL):
            raise ValueError(f"Unexpected {source} package: {device.package}")
        base = output / "regressions" / case
        prior = sorted(base.glob("attempt-*/result.json"), reverse=True)
        if args.resume and prior:
            last = json.loads(prior[0].read_text(encoding="utf-8"))
            if last["status"] == "passed" and last["identity"] == identity and last["harness_sha256"] == digest:
                installed_hash(device, identity)
                results[case] = {"status": "passed", "result": prior[0].relative_to(output).as_posix(), "reused": True}
                continue
        out = base / ("attempt-" + datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S.%fZ"))
        out.mkdir(parents=True)
        env = {**os.environ, "PIXEVAL_ANDROID_PACKAGE": NORMAL, "PIXEVAL_UI_OFFLINE": "1" if source == "fixed" else "0",
               "PYTHONUTF8": "1", "PYTHONIOENCODING": "utf-8", "PIXEVAL_UI_EVIDENCE": str(out)}
        record = {"case": case, "started": now(), "status": "running", "source": source, "identity": identity,
                  "harness_sha256": digest, "steps": []}
        save(out / "result.json", record)
        with (out / "run.log").open("w", encoding="utf-8", buffering=1) as log:
            try:
                record["installed_before"] = installed_hash(device, identity)
                with blocked_uids(device, [device.package]) as guards:
                    record["uid"], record["network_guards"] = guards[device.package]
                    save(out / "result.json", record)
                    for name, filename, arguments in commands(case, device.serial, args.fixed_apk, out):
                        run_step(name, filename, arguments, env, out, record, log)
                    verify_metrics(case, out, record)
                record["installed_after"] = installed_hash(device, identity)
                record["status"] = "passed"
            except Exception as error:
                record.update(status="failed", error=str(error))
                log.write(traceback.format_exc())
            finally:
                record["finished"] = now()
                save(out / "result.json", record)
        results[case] = {"status": record["status"], "result": (out / "result.json").relative_to(output).as_posix()}
        print(device.serial, case, record["status"], record.get("error", ""), flush=True)
        if record["status"] == "failed" and args.fail_fast:
            break
    return {"passed": bool(results) and all(case["status"] == "passed" for case in results.values()), "cases": results}


if __name__ == "__main__":
    from ui_quality_audit import run
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--normal-apk", type=Path)
    parser.add_argument("--fixed-apk", type=Path)
    parser.add_argument("--output", type=Path, default=TESTS.parent / ".nsh/reports/ui-quality")
    parser.add_argument("--regression", dest="regressions", nargs="+", choices=REGRESSIONS, default=REGRESSIONS)
    parser.add_argument("--resume", action="store_true")
    parser.add_argument("--fail-fast", action="store_true")
    parser.set_defaults(layer="regressions")
    sys.exit(run(parser.parse_args()))
