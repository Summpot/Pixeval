"""Open a Pixeval series link cold, repeat it warm, and check the guest navigation stack."""
import argparse

from chapter_turns import Device, PACKAGE


def check(device):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use a disposable Android emulator")
    intent = ("-W", "--include-stopped-packages", "-a", "android.intent.action.VIEW", "-c", "android.intent.category.BROWSABLE",
              "-d", "pixeval://series/novel/91", "-p", PACKAGE)
    device.shell("am", "force-stop", PACKAGE)
    device.shell("am", "start", *intent)
    device.wait("ID · 91", "登录以查看此条目")
    device.choose("登录以查看此条目")
    device.wait("当前资料 · 本地访客")
    device.shell("am", "start", *intent)
    device.wait("当前资料 · 本地访客")
    device.shell("input", "keyevent", "4")
    device.wait("ID · 91", "登录以查看此条目")
    device.shell("am", "start", *intent)
    device.wait("ID · 91")
    device.shell("input", "keyevent", "4")
    device.wait("本地作品流")
    print(device.serial, "cold series link, guest sign-in and duplicate warm deliveries passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
