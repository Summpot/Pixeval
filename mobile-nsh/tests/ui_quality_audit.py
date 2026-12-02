"""Measure the installed guest and fixed-service Pixeval apps across the Android UI matrix.

Run on a rooted x86_64 API 26 or 37 AVD with both isolated candidate APKs installed:
    python mobile-nsh/tests/ui_quality_audit.py emulator-5594
Pass --normal-apk and --fixed-apk to require exact build hashes, --output to store
the raw trees/screens and --resume to reuse passing runs of the same code and APKs.
The default runs the visual matrix plus the historical Android regressions, including
one cold and eight warm mixed-gallery passes. Use --layer matrix or regressions and
--regression to schedule the performance runs on an otherwise idle host.
"""
import argparse
from contextlib import contextmanager, ExitStack
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time
import traceback
import uuid
from zipfile import ZipFile

TESTS = Path(__file__).resolve().parent
NORMAL = "io.github.pixeval.tests.uicandidate"
FIXED = "io.github.pixeval.tests.uioffline"
SIZES = ("390x844", "360x800", "1024x768")
SCALES = ("1.0", "1.5", "2.0")
MODES = {"light": "no", "dark": "yes"}
SOURCES = ("guest", "fixed")


def now():
    return datetime.now(timezone.utc).isoformat()


def save(path, data):
    tmp = path.with_name(path.name + "." + uuid.uuid4().hex + ".tmp")
    tmp.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    tmp.replace(path)


def harness_digest():
    names = ("ui_quality_audit.py", "quality_geometry.py", "guest_visual_audit.py", "ui_quality_fixed.py",
             "navigation_shell.py", "browse_flow.py", "chapter_turns.py", "home_rail.py", "offline_social.py",
             "offline_responses.py", "social_flows.py", "settings_acceptance.py", "system_theme.py")
    digest = hashlib.sha256()
    files = [TESTS / name for name in names] + [TESTS.parent / "nsh.json"]
    files += sorted((TESTS.parent / "locales").glob("*.json"))
    for file in files:
        name = file.relative_to(TESTS.parent).as_posix()
        digest.update(name.encode() + b"\0" + file.read_bytes() + b"\0")
    return digest.hexdigest()


def installed_identity(device, apk, tmp):
    from home_rail import fixture_identity
    from navigation_shell import candidate_identity
    if apk is None:
        remote = device.shell("pm", "path", device.package).removeprefix("package:")
        if not remote.startswith("/data/app/") or "\n" in remote:
            raise ValueError(f"Install the isolated candidate {device.package} first: {remote}")
        apk = tmp / (device.package + ".apk")
        subprocess.run(["adb", "-s", device.serial, "pull", remote, str(apk)], check=True, timeout=120)
    identity = candidate_identity(device, apk)
    with ZipFile(apk) as archive:
        library = archive.read("lib/x86_64/libnsh.so")
    identity["elf_sha256"] = hashlib.sha256(library).hexdigest()
    if device.package == FIXED:
        sdk, sha = fixture_identity(device, apk)
        assert sdk == identity["api"] and sha == identity["sha256"]
    elif b"No fixture response" in library or ("/data/user/0/" + FIXED + "/files").encode() in library:
        raise ValueError("Found the file-backed transport in the guest candidate")
    return identity, apk.resolve()


def display_settings(device):
    values = {}
    for key in ("size", "density"):
        match = re.search(r"Override [^:]+:\s*(\S+)", device.shell("wm", key))
        values[key] = match[1] if match else "reset"
    for key in ("font_scale", "accelerometer_rotation", "user_rotation"):
        values[key] = device.shell("settings", "get", "system", key)
    values["night"] = device.shell("cmd", "uimode", "night").rsplit(":", 1)[-1].strip()
    return values


@contextmanager
def original_settings(device, output):
    original = display_settings(device)
    if original["night"] not in ("yes", "no", "auto"):
        raise ValueError(f"Unexpected current night configuration {original['night']}")
    save(output / "original-settings.json", original)

    def verify_restoration():
        observed = display_settings(device)
        save(output / "restored-settings.json", observed)
        if original != observed:
            raise RuntimeError(f"Device settings differ after restoration: {observed} vs {original}")

    with ExitStack() as restore:
        restore.callback(verify_restoration)
        for key in ("size", "density"):
            restore.callback(device.shell, "wm", key, original[key])
        for key in ("font_scale", "accelerometer_rotation", "user_rotation"):
            if original[key] == "null":
                restore.callback(device.shell, "settings", "delete", "system", key)
            else:
                restore.callback(device.shell, "settings", "put", "system", key, original[key])
        restore.callback(device.shell, "cmd", "uimode", "night", original["night"])
        device.shell("settings", "put", "system", "accelerometer_rotation", "0")
        device.shell("settings", "put", "system", "user_rotation", "0")
        device.shell("wm", "density", "160")
        yield


def configure(device, size, scale, mode):
    expected = tuple(map(int, size.split("x")))
    device.shell("wm", "size", size)
    device.shell("settings", "put", "system", "font_scale", scale)
    device.shell("cmd", "uimode", "night", MODES[mode])
    deadline = time.monotonic() + 35
    while time.monotonic() < deadline:
        width_height = device.input_size()
        density = device.shell("wm", "density")
        night = device.shell("cmd", "uimode", "night")
        font = device.shell("settings", "get", "system", "font_scale")
        if (width_height == expected and re.findall(r"density:\s*(\d+)", density)[-1:] == ["160"]
                and float(font) == float(scale) and night.rsplit(":", 1)[-1].strip() == MODES[mode]):
            return {"logical_pixels": width_height, "density": density, "font_scale": font, "night": night,
                    "effective_resources": device.shell("am", "get-config").splitlines()[:2]}
        time.sleep(.25)
    raise RuntimeError(f"Requested {size}@160, {scale}, {mode}; observed {width_height}, {density}, {font}, {night}")


def measure(device, directory, source, mode, report):
    from guest_visual_audit import guest_screen
    from navigation_shell import snapshot
    from offline_social import blocked_uids
    from quality_geometry import audit_geometry
    from ui_quality_fixed import fixed_screens
    geometry, errors = {}, {}
    def capture_raw(d, name, *, ids=(), text=None):
        return snapshot(d, directory, name, ids=ids, text=text)

    def capture(d, name, *, ids=(), text=None):
        nodes, labels = capture_raw(d, name, ids=ids, text=text)
        try:
            geometry[name] = audit_geometry(d, directory, name, nodes, capture_raw)
        except (AssertionError, RuntimeError, ValueError) as error:
            errors[name] = str(error)
        save(directory / "geometry-summary.json", {"screens": geometry, "errors": errors})
        return nodes, labels

    with blocked_uids(device, [device.package]) as guards:
        report["uid"], report["network_guards"] = guards[device.package]
        save(directory / "case.json", report)
        try:
            report["pixels"] = (guest_screen(device, directory, capture, mode) if source == "guest"
                                else fixed_screens(device, directory, capture))
            if errors or not geometry:
                raise AssertionError(f"Screen geometry: {errors or 'no screen captures'}")
        except Exception:
            try:
                capture_raw(device, "failure-foreground")
            except Exception as failure:
                report["failure_snapshot_error"] = str(failure)
            raise


def previous(parent, identity, digest):
    if parent.is_dir():
        for entry in sorted(parent.glob("attempt-*/case.json"), reverse=True):
            record = json.loads(entry.read_text("utf-8"))
            if record.get("identity") == identity and record.get("harness_sha256") == digest:
                return record
    return None


def index_matrix(base, identities, digest):
    result = {"identities": identities, "harness_sha256": digest, "scenarios": {}, "passed": 0, "total": 18}
    for size in SIZES:
        for scale in SCALES:
            for mode in MODES:
                key = f"{size}-{scale}-{mode}"
                entries = {}
                for source in SOURCES:
                    last = previous(base / key / source, identities[source], digest)
                    entries[source] = {"status": last["status"], "result": last["relative_result"]} if last else {"status": "pending"}
                result["scenarios"][key] = entries
                result["passed"] += int(all(item["status"] == "passed" for item in entries.values()))
    result["complete_matrix"] = result["passed"] == result["total"]
    save(base / "matrix.json", result)
    return result


def run(args):
    os.environ.update(PIXEVAL_ANDROID_PACKAGE=NORMAL, PIXEVAL_UI_OFFLINE="1")
    from chapter_turns import Device
    from settings_acceptance import exclusive_serial
    devices = {key: Device(args.serial, package) for key, package in zip(SOURCES, (NORMAL, FIXED))}
    guest = devices["guest"]
    with exclusive_serial(args.serial), tempfile.TemporaryDirectory() as tmp:
        identities = {}
        identities["guest"], args.normal_apk = installed_identity(guest, args.normal_apk, Path(tmp))
        identities["fixed"], args.fixed_apk = installed_identity(devices["fixed"], args.fixed_apk, Path(tmp))
        if guest.shell("id", "-u") != "0":
            raise ValueError("Root the dedicated emulator for isolated fixture and UID checks")
        sdk = identities["guest"]["api"]
        base = args.output.resolve() / ("api-" + sdk) / args.serial
        booking = base / "runs" / (datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S") + "-" + uuid.uuid4().hex[:8])
        booking.mkdir(parents=True)
        digest = harness_digest()
        run = {"started": now(), "serial": args.serial, "identities": identities, "harness_sha256": digest,
               "checkout": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=TESTS, text=True).strip(),
               "command": sys.argv, "cases": [], "status": "running"}
        save(booking / "run.json", run)
        ok = True
        try:
            with ExitStack() as device_settings:
                if args.layer != "regressions":
                    device_settings.enter_context(original_settings(guest, booking))
                for size in args.sizes if args.layer != "regressions" else ():
                    for scale in args.scales:
                        for mode in args.modes:
                            key = f"{size}-{scale}-{mode}"
                            configured = None
                            for source in args.screens:
                                parent = base / key / source
                                prior = previous(parent, identities[source], digest)
                                if args.resume and prior and prior.get("status") == "passed":
                                    run["cases"].append({"case": key, "source": source, "reused": prior["relative_result"]})
                                    continue
                                attempt = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S.%fZ")
                                directory = parent / ("attempt-" + attempt)
                                directory.mkdir(parents=True)
                                record = {"started": now(), "case": key, "source": source, "identity": identities[source],
                                          "harness_sha256": digest, "status": "running",
                                          "relative_result": (directory / "case.json").relative_to(base).as_posix()}
                                save(directory / "case.json", record)
                                try:
                                    configured = configured or configure(guest, size, scale, mode)
                                    record["configuration"] = configured
                                    measure(devices[source], directory, source, mode, record)
                                    record["status"] = "passed"
                                except Exception as error:
                                    ok = False
                                    record.update(status="failed", error=str(error))
                                    (directory / "traceback.txt").write_text(traceback.format_exc(), encoding="utf-8")
                                finally:
                                    record["finished"] = now()
                                    save(directory / "case.json", record)
                                run["cases"].append({"case": key, "source": source, "result": record["relative_result"],
                                                     "status": record["status"]})
                                save(booking / "run.json", run)
                                index_matrix(base, identities, digest)
                                print(args.serial, key, source, record["status"], record.get("error", ""), flush=True)
                                if not ok and args.fail_fast:
                                    return 1
            if args.layer != "matrix":
                from quality_regressions import run_regressions
                regression = run_regressions(devices, identities, base, args)
                run["regressions"] = regression
                ok = ok and regression["passed"]
        finally:
            matrix = index_matrix(base, identities, digest)
            run.update(status="passed" if ok and sys.exc_info()[0] is None else "failed", finished=now(),
                       complete_device_matrix=matrix["complete_matrix"], passed_scenarios=matrix["passed"])
            save(booking / "run.json", run)
        return 0 if ok else 1


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--normal-apk", type=Path)
    parser.add_argument("--fixed-apk", type=Path)
    parser.add_argument("--output", type=Path, default=TESTS.parent / ".nsh/reports/ui-quality")
    parser.add_argument("--size", dest="sizes", nargs="+", choices=SIZES, default=SIZES)
    parser.add_argument("--scale", dest="scales", nargs="+", choices=SCALES, default=SCALES)
    parser.add_argument("--mode", dest="modes", nargs="+", choices=MODES, default=list(MODES))
    parser.add_argument("--screen", dest="screens", nargs="+", choices=SOURCES, default=SOURCES)
    parser.add_argument("--layer", choices=("all", "matrix", "regressions"), default="all")
    parser.add_argument("--regression", dest="regressions", nargs="+",
                        choices=("work-grid", "system-theme", "navigation-language", "talkback", "chapters", "mixed-flow"),
                        default=("work-grid", "system-theme", "navigation-language", "talkback", "chapters", "mixed-flow"))
    parser.add_argument("--resume", action="store_true")
    parser.add_argument("--fail-fast", action="store_true", help="Stop after recording the first failing capture")
    sys.exit(run(parser.parse_args()))
