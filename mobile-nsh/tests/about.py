"""Check offline credits, diagnostic preview and a cancelled system export on Android."""
import argparse
import re
import time
from pathlib import Path
from chapter_turns import Device, PACKAGE
from navigation import reveal
from section_evidence import capture_sections


def check(device, evidence=None):
    if not device.serial.startswith("emulator-") or device.shell("getprop","ro.kernel.qemu")!="1":
        raise RuntimeError("Use an isolated emulator")
    def open_about():
        device.shell("am","start","-S","-W","-n",PACKAGE+"/com.longbridge.nsh.AppActivity")
        device.choose("更多")
        device.tap(reveal(device,"导航 · 设置"))
        device.tap(reveal(device,"关于与反馈"))
        device.wait("赞助者","开源依赖")
    def capture(section):
        capture_sections(device, evidence, "about-tab-", ("release", "support", "libraries", "license", "report"), section)
    open_about()
    capture("release")
    device.choose("赞助者")
    capture("support")
    reveal(device,"探姬 · @PerolNotsfsssf")
    open_about()
    device.choose("开源依赖")
    capture("libraries")
    reveal(device,"async-compat 0.2.7 · Apache-2.0 OR MIT")
    open_about()
    device.choose("查看诊断日志")
    capture("report")
    device.tap(reveal(device,"另存到文件"))
    screen=device.wait("SAVE")
    assert any("pixeval-diagnostics" in k for k in screen),list(screen)
    device.shell("input","keyevent","4")
    if "SAVE" in device.screen():device.shell("input","keyevent","4")
    device.tap(reveal(device,"导出诊断日志"))
    end=time.monotonic()+30
    while time.monotonic()<end:
        focus=device.shell("dumpsys","activity","activities")
        if re.search(r"(?im)^.*(?:mResumedActivity|topResumedActivity).*?(?:ChooserActivity|ResolverActivity)",focus):break
        time.sleep(.3)
    else:raise RuntimeError("The Android share sheet did not come to the foreground")
    device.shell("input","keyevent","4")
    print(device.serial,"opened offline credits, previewed diagnostics and cancelled system save/share")


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    check(Device(args.serial), args.evidence)
