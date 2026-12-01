"""Import a desktop settings file on Android, check the preview, then restore the previous value."""
import argparse
import re
import tempfile
import time
import uuid
from pathlib import Path
from chapter_turns import Device, PACKAGE, open_settings
from navigation import reveal


def run(device):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated test emulator")
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"

    def start():
        device.shell("am", "start", "-S", "-W", "-n", activity)
        device.wait("更多")

    def cooldown():
        start()
        open_settings(device)
        device.tap(reveal(device, "API 请求设置"))
        screen = device.wait("保存设置")
        return next(int(m[1]) for label in screen if (m := re.fullmatch(r"请求冷却 · (\d+) 毫秒", label)))

    def open_transfer():
        start()
        device.choose("更多")
        device.tap(reveal(device, "导航 · 设置"))
        device.choose("设置迁移")

    def choose_file(name):
        device.choose("导入 settings.yaml")
        screen = device.wait("Show roots")
        if not any("Downloads" in k for k in screen):
            device.choose("Show roots")
            device.choose("Downloads")
        end = time.monotonic() + 30
        while time.monotonic() < end:
            box = next((v for k,v in device.screen().items() if k == name or k.startswith(name+",")),None)
            if box:
                device.tap(box)
                return
        raise RuntimeError("Settings fixture not found in Downloads")

    previous = cooldown()
    updated = 1200 if previous != 1200 else 700
    name = "settings-" + uuid.uuid4().hex[:8] + ".yaml"
    remote = "/sdcard/Download/" + name
    with tempfile.TemporaryDirectory() as tmp:
        local = Path(tmp)/name
        try:
            for desired in (updated,previous):
                local.write_text(f"NetworkSettings:\n  ApiRequestCooldown: {desired}\nSearchSettings:\n  SauceNaoApiKey: omitted-fixture\n", encoding="utf-8")
                device.adb("push",str(local),remote)
                open_transfer()
                choose_file(name)
                device.wait(f"API 请求间隔 · {desired}", "已跳过 · SearchSettings.SauceNaoApiKey")
                if desired == updated:
                    device.choose("取消更改")
                    assert cooldown() == previous
                    open_transfer()
                    choose_file(name)
                device.choose("应用这些设置")
                device.wait("设置已保存")
                assert cooldown() == desired
        finally:
            device.shell("rm","-f",remote)
    print(device.serial, "cancel kept original settings; applied import survived restart; previous value restored")


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    run(Device(parser.parse_args().serial))
