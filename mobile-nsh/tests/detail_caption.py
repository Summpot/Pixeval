"""Open an artwork with an HTML caption through the complete app and isolated Android transport."""

import argparse
import hashlib
import json
from pathlib import Path
from zipfile import ZipFile

from chapter_turns import Device
from navigation_shell import check, snapshot
from offline_candidate import PACKAGE, UI_PACKAGE
from offline_responses import responses
from offline_social import account, recording, without_network


WORK_ID = 9007199254740993
TITLE = "Caption boundary sample"
HTML = "<p>Sun &amp; rain<br>山</p><script>hidden()</script><p>Next</p>"


def detail_responses():
    routes = responses()
    recommendation = next(row for row in routes if row["name"] == "recommend")
    template = recommendation["replies"][0][1]["illusts"][0]
    work = dict(template, id=WORK_ID, title=TITLE, caption=HTML)
    routes.insert(0, {"name": "html-caption-detail", "method": "GET", "host": "app-api.pixiv.net",
                      "path": "/v1/illust/detail", "query": {"illust_id": str(WORK_ID)},
                      "replies": [(200, {"illust": work})]})
    return routes


def run(d, apk, output):
    check(d.package == PACKAGE == UI_PACKAGE, "Set PIXEVAL_UI_OFFLINE=1 for the dedicated fixture")
    sdk = d.shell("getprop", "ro.build.version.sdk")
    check(sdk in ("26", "37") and d.shell("getprop", "ro.product.cpu.abi") == "x86_64"
          and d.serial.startswith("emulator-") and d.shell("getprop", "ro.kernel.qemu") == "1"
          and d.shell("id", "-u") == "0", "Expected a rooted API26/37 x86_64 emulator")
    package_path = d.shell("pm", "path", d.package).removeprefix("package:")
    digest = hashlib.sha256(apk.read_bytes()).hexdigest()
    check(d.shell("sha256sum", package_path).split()[0] == digest, "Installed and supplied APK hashes differ")
    with ZipFile(apk) as archive:
        library = archive.read("lib/x86_64/libnsh.so")
        check(all(marker in library for marker in (b"No fixture response", b"fixture_png",
                  f"/data/user/0/{UI_PACKAGE}/files".encode())), "Missing the private fixture transport")

    out = output / ("api-" + sdk)
    out.mkdir(parents=True, exist_ok=True)
    trace = out / "requests.tsv"
    report = {"package": d.package, "apk_sha256": digest, "api": sdk, "serial": d.serial,
              "work_id": str(WORK_ID), "fixture_caption_html": HTML, "source": "private file-backed responses"}
    try:
        with without_network(d) as (uid, guards), recording(d, trace, detail_responses()):
            report.update(uid=uid, network_guards=guards)
            account(d, "Fixture Reader · 42", "offline-refresh")
            pid = d.shell("pidof", d.package)
            check(pid.isdecimal(), "Expected one running app process")
            report["pid_before_open"] = pid
            d.shell("am", "start", "-W", "-a", "android.intent.action.VIEW", "-d",
                    f"pixeval://illust/{WORK_ID}", "-p", d.package)
            _, labels = snapshot(d, out, "detail", text=TITLE)
            check(f"ID · {WORK_ID}" in labels, "Displayed artwork ID differs from the requested ID")
            report["detail_title"] = TITLE
            report["caption_text_visible_in_first_viewport"] = any("Sun & rain" in text for text in labels)
            report["pid_after_open"] = d.shell("pidof", d.package)
            check(report["pid_after_open"] == pid, "The app process restarted while opening the artwork")
            d.shell("input", "keyevent", "4")
            snapshot(d, out, "back-home", ids=("home-account",))
            check(d.shell("pidof", d.package) == pid, "The app process restarted before returning home")
        calls = [line.split("\t") for line in trace.read_text().splitlines()]
        check(any(fields == ["GET", "/v1/illust/detail", "html-caption-detail", "200"] for fields in calls),
              "The file transport did not return the HTML fixture for this artwork")
        report["status"] = "passed"
    except Exception as error:
        report.update(status="failed", error=str(error))
        raise
    finally:
        (out / "measurements.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(report))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--apk", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    run(Device(args.serial, PACKAGE), args.apk, args.output)
