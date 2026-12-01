"""Check local subscription creation, restart and cancellation on a guest emulator."""
import argparse
import time
import uuid
from pathlib import Path
from chapter_turns import Device, PACKAGE, reveal, open_downloads
from navigation_shell import snapshot
from output_settings import switch_state
from social_flows import type_in


def check(device, evidence=None):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated Android emulator")
    uid = str(2**53 + 2*int(uuid.uuid4().hex[:9], 16) + 1)
    label = "展开文件夹 " + uid
    remove = "取消订阅 · " + uid

    def open_list():
        device.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
        open_downloads(device)
        device.tap(reveal(device, "订阅下载"))
        device.wait("添加订阅")

    open_list()
    assert label not in device.screen()
    if evidence:
        evidence.mkdir(parents=True, exist_ok=True)
        snapshot(device, evidence, "overview", ids=("subscription-overview", "subscription-pending"))
    device.choose("同步设置")
    before = switch_state(device, "subscription-foreground")
    background = switch_state(device, "subscription-background")
    device.tap(reveal(device, "id:subscription-foreground"))
    assert switch_state(device, "subscription-foreground") != before
    if evidence:
        snapshot(device, evidence, "draft", ids=("subscription-settings-apply", "subscription-foreground"))
    device.shell("input", "keyevent", "4")
    device.wait("添加订阅")
    device.choose("同步设置")
    assert switch_state(device, "subscription-foreground") == before
    assert switch_state(device, "subscription-background") == background
    device.choose("id:subscription-settings-apply")
    device.choose("添加订阅")
    type_in(device, "id:subscription-target", uid)
    device.choose("保存订阅")
    reveal(device, label)
    open_list()
    assert remove not in device.screen()
    device.tap(reveal(device, label))
    device.tap(reveal(device, remove))
    device.choose("保留订阅")
    device.tap(reveal(device, remove))
    screen = device.wait("保留订阅", "取消订阅")
    device.tap(screen["取消订阅"])
    end = time.monotonic() + 20
    while time.monotonic() < end:
        screen = device.screen()
        if "添加订阅" in screen and label not in screen and remove not in screen:
            break
    else:
        raise AssertionError("The deleted subscription is still visible")
    print(device.serial, "guest subscription persisted, cancellation was confirmed, folder removed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    check(Device(args.serial), args.evidence)
