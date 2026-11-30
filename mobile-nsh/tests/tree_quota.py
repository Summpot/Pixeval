"""Exercise the production SAF publisher against an Android provider which returns ENOSPC on write."""
import argparse
import tempfile
from pathlib import Path
from chapter_turns import Device
from diagnostic_share import build


def check(device):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated Android emulator")
    package = "io.github.pixeval.tests.treequota"
    if "package:" + package in device.shell("pm", "list", "packages", package).splitlines():
        raise RuntimeError("The fixture is already installed")
    production = Path(__file__).resolve().parents[1] / "android" / "src"
    with tempfile.TemporaryDirectory() as temp:
        apk = build(Path(temp), "tree-quota", [production / name for name in ("PixevalFolder.java", "TreePublication.java")])
        device.adb("install", "-t", str(apk))
        try:
            report = device.shell("am", "instrument", "-w", package + "/io.github.pixeval.mobile.CheckQuota")
            assert "verification=ENOSPC retained prior bytes; retry replaced only the selected file" in report, report
            assert "INSTRUMENTATION_CODE: -1" in report, report
            print(device.serial, report, flush=True)
        finally:
            device.adb("uninstall", package)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
