"""Check that Android's system text scale changes rendered type and preserves navigation."""
import argparse

from chapter_turns import Device, PACKAGE, reveal


def check(d):
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated emulator")
    original = d.shell("settings", "get", "system", "font_scale")
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"
    ink = []
    try:
        for scale in ["1.0", "1.5"]:
            d.shell("settings", "put", "system", "font_scale", scale)
            d.shell("am", "start", "-S", "-W", "-n", activity)
            heading = "阅读已下载的作品"
            screen = d.wait(heading, "更多")
            image = d.screenshot().crop(screen[heading])
            background = image.getpixel((0, 0))
            mask = image.point(lambda p: 255 if abs(p - background) > 48 else 0)
            bounds = mask.getbbox()
            if bounds is None:
                raise AssertionError(("missing heading ink", screen[heading]))
            ink.append(bounds[3] - bounds[1])
            d.choose("更多")
            d.tap(reveal(d, "导航 · 设置"))
            d.tap(reveal(d, "API 请求设置"))
            reveal(d, "图片镜像主机")
            d.shell("input", "keyevent", "4")
            d.wait("API 请求设置", "设置迁移")
        print(d.serial, "heading ink heights", ink, "at 1.0x/1.5x", flush=True)
        assert ink[1] >= ink[0] * 1.2, ink
    finally:
        if original in ["", "null"]:
            d.shell("settings", "delete", "system", "font_scale")
        else:
            d.shell("settings", "put", "system", "font_scale", original)
        d.shell("am", "force-stop", PACKAGE)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
