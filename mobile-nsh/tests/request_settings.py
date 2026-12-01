"""Check the accessible API platform control, save, relaunch and restore on a test emulator."""
import argparse

from chapter_turns import Device, PACKAGE, reveal


def check(device):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use a disposable emulator profile")

    def open_settings():
        device.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
        device.wait("本地作品流")
        image = device.screenshot()
        x = str(image.width // 2)
        for _ in range(8):
            controls = device.screen()
            if "API 请求设置" in controls:
                device.tap(controls["API 请求设置"])
                return device.wait("保存设置")
            device.shell("input", "swipe", x, str(int(image.height * .77)), x, str(int(image.height * .3)), "300")
        raise RuntimeError("API settings were not reachable")

    def platform(controls):
        return next(name for name in ["Android", "iOS"] if f"目标平台 · {name}" in controls)

    def select(current, target):
        device.choose(f"目标平台 · {current}")
        device.choose(target)
        device.choose("保存设置")
        device.wait(f"目标平台 · {target}")
        reveal(device, "已保存 API 请求设置")

    initial = open_settings()
    previous = platform(initial)
    cooldown = next(label for label in initial if label.startswith("请求冷却 · "))
    target = "iOS" if previous == "Android" else "Android"
    try:
        select(previous, target)
        controls = open_settings()
        if cooldown not in controls or platform(controls) != target:
            raise RuntimeError("Saved settings did not survive process restart")
    finally:
        restored = platform(open_settings())
        if restored != previous:
            select(restored, previous)
            assert platform(open_settings()) == previous
    print(device.serial, "platform label, persistence and restore passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
