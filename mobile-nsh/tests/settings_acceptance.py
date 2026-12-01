"""Run Phase 5 App.tsx tests on one Android emulator, retaining each attempt independently.

Pass --group flows or --group settings on separate AVDs of each API level. To repeat
part of a group, pass --cases followed by the names printed by --list.
"""

import argparse
from contextlib import contextmanager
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
from zipfile import ZipFile

TESTS = Path(__file__).resolve().parent
NORMAL = "io.github.pixeval.tests.uicandidate"
FLOWS = {
    "queue-files": ("queue_files.py", ("--evidence", "{out}")),
    "subscriptions": ("subscriptions.py", ("--evidence", "{out}")),
    "subscriptions-fixed": ("offline_social.py", ("{trace}", "--subscriptions")),
    "image-search": ("image_search.py", ("--evidence", "{out}")),
    "image-clipboard": ("image_search.py", ("--clipboard", "--evidence", "{out}")),
    "image-search-fixed": ("offline_social.py", ("{trace}", "--images")),
    "accounts-fixed": ("offline_social.py", ("{trace}", "--profile")),
}
SETTINGS = {
    "output-settings": ("output_settings.py", ()),
    "settings-transfer": ("settings_transfer.py", ()),
    "about": ("about.py", ("--evidence", "{out}")),
    "help": ("help.py", ("--evidence", "{out}")),
    "blocked-artists": ("blocked_artists.py", ()),
    "request-settings": ("request_settings.py", ()),
    "home-cards": ("home_cards.py", ()),
    "navigation": ("navigation.py", ()),
    "editor-keyboard": ("tablet_keyboard.py", ()),
}
CASES = {**FLOWS, **SETTINGS}


def utc_now():
    return datetime.now(timezone.utc).isoformat()


def write_json(path, data):
    temporary = path.with_suffix(".tmp")
    temporary.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    temporary.replace(path)


@contextmanager
def exclusive_serial(serial):
    # OS locks are released even when the worker exits unexpectedly.
    with (Path(tempfile.gettempdir()) / f"pixeval-settings-{serial}.lock").open("a+b") as lock:
        try:
            if os.name == "nt":
                import msvcrt
                lock.seek(0)
                msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
            else:
                import fcntl
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError as error:
            raise RuntimeError(f"A settings suite already owns {serial}") from error
        yield


def next_directory(parent, name):
    count = 1
    while True:
        directory = parent / (name if count == 1 else f"{name}-attempt-{count}")
        try:
            directory.mkdir(parents=True)
            return directory, count
        except FileExistsError:
            count += 1


def capture_final_screen(device, directory):
    """Capture the foreground after the script returns, before releasing its UID guard."""
    adb = ["adb", "-s", device.serial]
    errors = {}
    try:
        png = subprocess.check_output([*adb, "exec-out", "screencap", "-p"], timeout=30)
        if not png.startswith(b"\x89PNG\r\n\x1a\n"):
            raise ValueError("screencap did not return a PNG")
        (directory / "final.png").write_bytes(png)
    except (OSError, subprocess.SubprocessError, ValueError) as error:
        errors["png"] = str(error)
    try:
        remote = "/data/local/tmp/pixeval-settings-window.xml"
        reply = device.shell("uiautomator", "dump", remote)
        if "dumped to" not in reply:
            raise ValueError(reply)
        xml = subprocess.check_output([*adb, "exec-out", "cat", remote], timeout=30)
        (directory / "final.xml").write_bytes(xml)
    except (OSError, subprocess.SubprocessError, ValueError) as error:
        errors["xml"] = str(error)
    return errors


def run_case(serial, name, apk, parent, checkout):
    from chapter_turns import Device
    from home_rail import FIXTURE, fixture_identity
    from navigation_shell import candidate_identity
    from offline_social import blocked_uids

    filename, flags = CASES[name]
    fixed = filename == "offline_social.py"
    package = FIXTURE if fixed else NORMAL
    directory, attempt = next_directory(parent, name)
    device = Device(serial, package)
    script = TESTS / filename
    paths = {"{trace}": str(directory / "requests.tsv"), "{out}": str(directory)}
    arguments = [paths.get(flag, flag) for flag in flags]
    command = [sys.executable, "-B", "-X", "utf8", "-u", str(script), serial, *arguments]
    env = {**os.environ, "PIXEVAL_ANDROID_PACKAGE": NORMAL, "PIXEVAL_UI_OFFLINE": "1" if fixed else "0",
           "PIXEVAL_UI_EVIDENCE": str(directory), "PYTHONUTF8": "1"}
    report = {"serial": serial, "case": name, "attempt": attempt, "directory": str(directory),
              "source": "isolated file-backed service" if fixed else "normal guest app and local files",
              "apk": str(apk), "package": package, "command": command, "cwd": str(TESTS),
              "script_sha256": hashlib.sha256(script.read_bytes()).hexdigest(), "test_checkout": checkout,
              "started": utc_now(), "exit_code": None, "status": "running"}
    started = time.monotonic()
    write_json(directory / "result.json", report)
    try:
        if fixed:
            api, digest = fixture_identity(device, apk)
            report.update(api=api, abi="x86_64", sha256=digest)
        else:
            report.update(candidate_identity(device, apk))
            with ZipFile(apk) as archive:
                library = archive.read("lib/x86_64/libnsh.so")
            if b"No fixture response" in library or b"/data/user/0/io.github.pixeval.tests.uioffline/files" in library:
                raise RuntimeError("The normal APK contains the isolated file-backed transport")
        if device.shell("id", "-u") != "0":
            raise RuntimeError("The acceptance UID guards require a rooted Android emulator")
        with blocked_uids(device, [package]) as guards:
            report["uid"], report["network_guards"] = guards[package]
            write_json(directory / "result.json", report)
            with (directory / "run.log").open("wb") as log:
                result = subprocess.run(command, cwd=TESTS, env=env, stdout=log, stderr=subprocess.STDOUT)
            report["exit_code"] = result.returncode
            report["snapshot_errors"] = capture_final_screen(device, directory)
            result.check_returncode()
        report["installed_after"] = candidate_identity(device, apk)["sha256"]
        report["status"] = "passed"
    except Exception as error:
        report.update(status="failed", error=str(error))
    finally:
        report.update(seconds=round(time.monotonic() - started, 2), finished=utc_now())
        write_json(directory / "result.json", report)
    print(serial, name, report["status"], directory, flush=True)
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial", nargs="?")
    select = parser.add_mutually_exclusive_group(required=True)
    select.add_argument("--group", choices=("flows", "settings"))
    select.add_argument("--cases", choices=CASES, nargs="+")
    select.add_argument("--list", action="store_true")
    parser.add_argument("--normal-apk", type=Path)
    parser.add_argument("--fixed-apk", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--retries", type=int, default=0, help="extra attempts per failed case")
    args = parser.parse_args()
    if args.list:
        print("flows:", *FLOWS)
        print("settings:", *SETTINGS)
        return 0
    if not re.fullmatch(r"emulator-\d+", args.serial or "") or not args.output or args.retries < 0:
        parser.error("Supply an emulator serial, --output and a nonnegative retry count")
    names = args.cases or list(FLOWS if args.group == "flows" else SETTINGS)
    fixed_cases = [name for name in names if CASES[name][0] == "offline_social.py"]
    if (fixed_cases and args.fixed_apk is None) or (len(names) > len(fixed_cases) and args.normal_apk is None):
        parser.error("Supply the applicable --normal-apk and/or --fixed-apk for the selected cases")

    # Imported guards resolve their two allowed isolated packages once per Python process.
    os.environ.update(PIXEVAL_ANDROID_PACKAGE=NORMAL, PIXEVAL_UI_OFFLINE="1")
    from chapter_turns import Device
    checkout = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=TESTS, text=True).strip()
    with exclusive_serial(args.serial):
        device = Device(args.serial, NORMAL)
        sdk = device.shell("getprop", "ro.build.version.sdk")
        if sdk not in ("26", "37") or device.shell("getprop", "ro.product.cpu.abi") != "x86_64" or \
                device.shell("getprop", "ro.kernel.qemu") != "1":
            parser.error("Expected an x86_64 API 26 or 37 emulator")
        parent = args.output.resolve() / ("api-" + sdk) / args.serial
        suite, _ = next_directory(parent, "suite")
        report = {"serial": args.serial, "api": sdk, "cases": names, "started": utc_now(), "attempts": []}
        write_json(suite / "results.json", report)
        passed = True
        for name in names:
            apk = args.fixed_apk if name in fixed_cases else args.normal_apk
            for _ in range(args.retries + 1):
                result = run_case(args.serial, name, apk.resolve(), parent, checkout)
                report["attempts"].append({"case": name, "status": result["status"], "directory": result["directory"]})
                write_json(suite / "results.json", report)
                if result["status"] == "passed":
                    break
            else:
                passed = False
        report.update(passed=passed, finished=utc_now())
        write_json(suite / "results.json", report)
        return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
