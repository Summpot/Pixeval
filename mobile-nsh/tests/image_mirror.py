"""Check mirror validation, persistence and clearing on a disposable emulator."""
import argparse
import re
import time
import xml.etree.ElementTree as ET

from chapter_turns import Device, PACKAGE, reveal, open_settings


def check(d):
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use a disposable emulator")

    def open_mirror():
        d.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
        open_settings(d)
        d.tap(reveal(d, "API 请求设置"))
        d.wait("保存设置")

    def field():
        d.wait("图片镜像主机")
        root = ET.fromstring(d.adb("exec-out", "cat", "/data/local/tmp/pixeval-chapter-window.xml"))
        node, = [n for n in root.iter("node") if n.get("class") == "android.widget.EditText"]
        return node.get("text", ""), tuple(map(int, re.findall(r"\d+", node.get("bounds"))))

    def set_host(value):
        old, bounds = field()
        d.tap(bounds)
        if old and old != hint:
            d.shell("input", "keyevent", "123")
            d.shell("input", "keyevent", *(["67"] * len(old)))
        if value:
            d.shell("input", "text", value)
        ime = d.shell("dumpsys", "input_method")
        if "mInputShown=true" in ime or "inputShown=true" in ime:
            d.shell("input", "keyevent", "4")
        previous = None
        end = time.monotonic() + 20
        while time.monotonic() < end:
            screen = d.screen()
            bounds = screen.get("保存设置")
            if bounds and bounds == previous:
                d.tap(bounds)
                return
            previous = bounds
        raise RuntimeError("Save control did not settle after editing")

    open_mirror()
    hint = "留空使用 i.pximg.net"
    if field()[0] not in ("", hint):
        raise RuntimeError("This test requires a profile with an empty mirror")
    try:
        set_host("images.example/path")
        reveal(d, "图片镜像须为主机名，可带端口", "Error: 图片镜像须为主机名，可带端口")
        open_mirror()
        assert field()[0] in ("", hint)
        set_host("images.example")
        d.wait("已保存 API 请求设置")
        open_mirror()
        assert field()[0] == "images.example"
    finally:
        open_mirror()
        if field()[0] == "images.example":
            set_host("")
            d.wait("已保存 API 请求设置")
    open_mirror()
    assert field()[0] in ("", hint)
    print(d.serial, "invalid mirror rejected, valid host survived restart, original direct routing restored")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
