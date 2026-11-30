"""Open a Pixeval series link cold, repeat it warm, and check the guest navigation stack."""
import argparse

from chapter_turns import Device, PACKAGE


def check(device, share_text=False):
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
    if share_text:
        send = ("--include-stopped-packages", "-a", "android.intent.action.SEND",
                "-t", "text/plain", "-p", PACKAGE, "--es", "android.intent.extra.TEXT")
        device.shell("am", "force-stop", PACKAGE)
        # adb shell receives an already quoted value with the share caption.
        url = "'Pixeval fixture https://www.pixiv.net/en/artworks/82'"
        device.shell("am", "start", *send, url)
        device.wait("ID · 82", "登录以查看此条目")
        device.shell("am", "start", *send, url)
        device.wait("ID · 82")
        device.shell("input", "keyevent", "4")
        device.wait("本地作品流")
        device.shell("am", "start", *send, "https://example.invalid/")
        device.wait("无法识别此 Pixiv 作品、用户或系列链接")
        print(device.serial, "cold and repeated text share, caption and unknown URL passed")
    print(device.serial, "cold series link, guest sign-in and duplicate warm deliveries passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--share-text", action="store_true")
    args = parser.parse_args()
    check(Device(args.serial), args.share_text)
