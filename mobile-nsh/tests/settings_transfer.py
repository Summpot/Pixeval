"""Import a desktop settings file on Android, check the preview, then restore the previous value."""
import argparse
import os
import re
import tempfile
import time
import uuid
from pathlib import Path
from chapter_turns import Device, PACKAGE, open_settings
from navigation import reveal
from navigation_shell import snapshot
from settings_observation import expect_value, labels_for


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
        reveal(device, "id:request-cooldown-value")
        screen = device.screen()
        return next(int(m[1]) for label in screen if (m := re.fullmatch(r"请求冷却 · (\d+) 毫秒", label)))

    def open_transfer():
        start()
        device.choose("更多")
        device.tap(reveal(device, "导航 · 设置"))
        device.tap(reveal(device, "设置迁移"))

    def choose_file(name):
        device.tap(reveal(device, "导入 settings.yaml"))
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
                expect_value(device, "transfer-preview", [f"{label} · {desired}" for label in labels_for("transfer","transfer.ApiRequestCooldown")])
                expect_value(device, "transfer-preview", [label.replace("%{path}", "SearchSettings.SauceNaoApiKey")
                                                          for label in labels_for("transfer","transfer.Skipped")])
                if desired == updated:
                    if out := os.environ.get("PIXEVAL_UI_EVIDENCE"):
                        snapshot(device, Path(out), "settings-import-preview", ids=("transfer-preview",))
                        assert "omitted-fixture" not in (Path(out)/"settings-import-preview.xml").read_text(encoding="utf-8")
                    device.tap(reveal(device, "取消更改"))
                    assert cooldown() == previous
                    open_transfer()
                    choose_file(name)
                device.tap(reveal(device, "应用这些设置"))
                reveal(device, "设置已保存")
                assert cooldown() == desired
        finally:
            device.shell("rm","-f",remote)
    print(device.serial, "cancel kept original settings; applied import survived restart; previous value restored")


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    run(Device(parser.parse_args().serial))
