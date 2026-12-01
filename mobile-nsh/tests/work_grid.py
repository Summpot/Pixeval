"""Exercise the online WorkGrid on Android with a deterministic paginated card fixture.

From mobile-nsh, package tests/fixtures/WorkGrid.tsx with the usual Android
build flags and --id io.github.pixeval.tests.workgrid. Install that test APK.
"""
import argparse
from pathlib import Path
import re
import time

from chapter_turns import Device
from navigation_shell import candidate_identity


def check(d, languages=False):
    package = d.package
    assert package in ("io.github.pixeval.tests.workgrid", "io.github.pixeval.tests.uiworkgrid")
    assert d.serial.startswith("emulator-") and d.shell("getprop", "ro.kernel.qemu") == "1"
    def override(key):
        value = re.search(r"Override [^:]+:\s*(\S+)", d.shell("wm", key))
        return value[1] if value else "reset"

    def works():
        return {int(k[3:]): bounds for k, bounds in d.screen().items() if re.fullmatch(r"作品 \d+", k)}

    size, density = override("size"), override("density")
    try:
        d.shell("wm", "density", "160")
        d.shell("wm", "size", "390x740")
        d.shell("am", "start", "-S", "-W", "-n", package + "/com.longbridge.nsh.AppActivity")
        d.wait("作品 1", "作品 2")
        if languages:
            cases = {
                "en": ("Layout · Grid", "Display density · Standard", "Sort loaded works · Source order"),
                "fr": ("Disposition · Grille", "Densité d’affichage · Standard", "Trier les œuvres chargées · Ordre de la source"),
                "ru": ("Вид · Сетка", "Плотность · Стандартно", "Сортировка загруженных работ · Порядок источника"),
                "zh": ("布局 · 网格", "显示密度 · 标准", "本地排序 · 来源顺序"),
            }
            for locale, expected in cases.items():
                d.choose("Fixture language")
                d.choose(locale)
                d.wait(*expected)
                assert set(expected).issubset(d.raw_labels()), (locale, expected)
        d.choose("布局 · 网格")
        d.choose("瀑布流")
        d.wait("布局 · 瀑布流")
        d.shell("input", "swipe", "190", "640", "190", "186", "270")
        time.sleep(.8)
        before = works()
        assert before and min(before) > 1, before
        d.choose("追加下一页")
        assert works() == before, "Appending changed the visible work bounds"
        d.choose("显示密度 · 标准")
        d.choose("紧凑")
        d.wait("显示密度 · 紧凑")
        compact = works()
        assert before.keys() & compact.keys(), (before, compact)
        d.choose("屏蔽样本乙")
        d.wait("解除屏蔽")
        visible = works()
        assert compact.keys() & visible.keys() and not any(i % 5 == 0 for i in visible), visible
        d.shell("wm", "size", "820x390")
        d.wait("解除屏蔽", "显示密度 · 紧凑")
        rotated = works()
        assert visible.keys() & rotated.keys(), (visible, rotated)
        d.choose("本地排序 · 来源顺序")
        d.choose("收藏数降序")
        d.wait("本地排序 · 收藏数降序")
        for _ in range(30):
            if 119 in works():
                break
            d.shell("input", "swipe", "410", "153", "410", "350", "105")
        d.choose("作品 119")
        d.wait("已选 119")
        print(d.serial, "100 + 20 cards; identical append bounds, density and hidden-author filter survived rotation; selected 119")
    finally:
        d.shell("wm", "size", size)
        d.shell("wm", "density", density)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--app", action="store_true", help="use the full App.tsx with file-backed image and API responses")
    parser.add_argument("--apk", type=Path, help="file-backed full APK to match with the installed package")
    parser.add_argument("--output", type=Path, help="folder for native layout, screenshot, request and pixel evidence")
    parser.add_argument("--component-package", choices=("io.github.pixeval.tests.workgrid", "io.github.pixeval.tests.uiworkgrid"),
                        default="io.github.pixeval.tests.workgrid")
    parser.add_argument("--languages", action="store_true", help="switch the isolated grid among all four UI languages")
    args = parser.parse_args()
    if args.app:
        if not args.apk or not args.output:
            parser.error("--app requires --apk and --output")
        from browse_flow import run
        from offline_candidate import PACKAGE
        run(Device(args.serial, PACKAGE), args.apk, args.output)
    else:
        device = Device(args.serial, args.component_package)
        if args.apk:
            print(candidate_identity(device, args.apk), flush=True)
        check(device, args.languages)
