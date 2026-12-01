"""Check local subscription creation, restart and cancellation on a guest emulator."""
import argparse
import time
import uuid
from chapter_turns import Device, PACKAGE, reveal, open_downloads


def check(device):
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
    device.choose("添加订阅")
    device.choose("订阅来源 ID")
    device.shell("input", "text", uid)
    device.choose("保存订阅")
    reveal(device, label)
    open_list()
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
    check(Device(parser.parse_args().serial))
