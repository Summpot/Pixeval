"""Exercise guest artist blocking with a 64-bit UID on an isolated emulator."""
import argparse
import os
from pathlib import Path
from chapter_turns import Device, PACKAGE, open_settings, reveal
from navigation_shell import snapshot


def check(device, evidence=None):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated Android emulator")
    uid = "9007199254740993"
    label = "UID · " + uid

    def open_list():
        device.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
        open_settings(device)
        device.tap(reveal(device, "屏蔽作者"))
        device.wait("添加屏蔽")

    def capture(stage, text):
        if evidence:
            evidence.mkdir(parents=True, exist_ok=True)
            snapshot(device, evidence, stage, ids=("blocked-uid", "blocked-add"), text=text)

    open_list()
    device.wait("暂无屏蔽作者")
    device.wait("作者 UID")
    device.choose("id:blocked-uid")
    device.shell("input", "text", uid)
    if "mInputShown=true" in device.shell("dumpsys", "input_method"):
        device.shell("input", "keyevent", "4")
    device.choose("添加屏蔽")
    device.wait(label)
    capture("blocked-added", label)
    open_list()
    device.wait(label)
    capture("blocked-restarted", label)
    device.choose("解除屏蔽 " + uid)
    device.wait("暂无屏蔽作者")
    capture("blocked-removed", "暂无屏蔽作者")
    print(device.serial, "blocked UID", uid, "persisted across process restart and was removed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--evidence", type=Path, default=os.getenv("PIXEVAL_UI_EVIDENCE"))
    args = parser.parse_args()
    check(Device(args.serial), args.evidence)
