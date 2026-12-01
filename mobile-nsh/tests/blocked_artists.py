"""Exercise guest artist blocking with a 64-bit UID on an isolated emulator."""
import argparse
from chapter_turns import Device, PACKAGE, open_settings, reveal


def check(device):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated Android emulator")
    uid = "9007199254740993"
    label = "UID · " + uid

    def open_list():
        device.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
        open_settings(device)
        device.tap(reveal(device, "屏蔽作者"))
        device.wait("添加屏蔽")

    open_list()
    device.wait("暂无屏蔽作者")
    device.wait("作者 UID")
    device.choose("id:blocked-uid")
    device.shell("input", "text", uid)
    if "mInputShown=true" in device.shell("dumpsys", "input_method"):
        device.shell("input", "keyevent", "4")
    device.choose("添加屏蔽")
    device.wait(label)
    open_list()
    device.wait(label)
    device.choose("解除屏蔽 " + uid)
    device.wait("暂无屏蔽作者")
    print(device.serial, "blocked UID persisted across process restart and was removed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
