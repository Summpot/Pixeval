"""Check the accessible API platform control, save, relaunch and restore on a test emulator."""
import argparse
import os
from pathlib import Path

from chapter_turns import Device, PACKAGE, reveal, open_settings
from slider_geometry import audit_slider


def check(device):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use a disposable emulator profile")

    def open_request_settings():
        device.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
        open_settings(device)
        device.tap(reveal(device, "API 请求设置"))
        reveal(device, "id:request-target")
        return device.screen()

    def platform(controls):
        return next(name for name in ["Android", "iOS"] if f"目标平台 · {name}" in controls)

    def select(current, target):
        device.tap(reveal(device, f"目标平台 · {current}"))
        device.choose(target)
        device.tap(reveal(device, "id:request-save"))
        reveal(device, f"目标平台 · {target}")
        reveal(device, "已保存 API 请求设置")

    initial = open_request_settings()
    previous = platform(initial)
    cooldown = next(label for label in initial if label.startswith("请求冷却 · "))
    target = "iOS" if previous == "Android" else "Android"
    if out := os.environ.get("PIXEVAL_UI_EVIDENCE"):
        audit_slider(device, "request-cooldown", Path(out), "request-cooldown", "request-cooldown-value")
    try:
        select(previous, target)
        controls = open_request_settings()
        if cooldown not in controls or platform(controls) != target:
            raise RuntimeError("Saved settings did not survive process restart")
    finally:
        restored = platform(open_request_settings())
        if restored != previous:
            select(restored, previous)
            assert platform(open_request_settings()) == previous
    print(device.serial, "platform label, persistence and restore passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
