"""Check the default home-card layout at phone and tablet sizes on a disposable emulator."""
import argparse
import re
from chapter_turns import Device, PACKAGE, reveal


def check(d):
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated emulator")
    def override(setting):
        value = re.search(r"Override [^:]+:\s*(\S+)", d.shell("wm", setting))
        return value[1] if value else "reset"
    before_size, before_density = override("size"), override("density")
    try:
        d.shell("wm", "density", "160")
        for size, columns in [("390x844", 1), ("768x1024", 2), ("1180x820", 3)]:
            d.shell("wm", "size", size)
            d.shell("am", "start", "-S", "-W", "-n", PACKAGE+"/com.longbridge.nsh.AppActivity")
            d.tap(reveal(d, "id:home-edit"))
            d.tap(reveal(d, "id:home-layout-preview"))
            d.wait("登录后可加载卡片预览")
            cards = tuple(f"id:home-preview-{index}" for index in range(3))
            actions = tuple("查看全部 · " + name for name in ("特辑", "推荐画师", "推荐作品"))
            screen = d.wait(*cards, *actions)
            a, b, c = [screen[card] for card in cards]
            for card, action in zip(cards, actions):
                x1, y1, x2, y2 = screen[card]
                left, top, right, bottom = screen[action]
                assert x1 <= left < right <= x2 and y1 <= top < bottom <= y2, (size, card, action)
            if columns == 1:
                assert a[1] < b[1] < c[1], (size, a, b, c)
            elif columns == 2:
                assert abs(a[1] - b[1]) <= 2 and a[0] < b[0] and b[1] < c[1], (size, a, b, c)
            else:
                assert a[0] < b[0] < c[0] and max(a[1], b[1], c[1])-min(a[1], b[1], c[1]) <= 2, (size, a, b, c)
            print(d.serial, size, columns, "columns in source order", flush=True)
    finally:
        d.shell("wm", "size", before_size)
        d.shell("wm", "density", before_density)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
