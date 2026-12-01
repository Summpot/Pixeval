"""Exercise the online WorkGrid on Android with a deterministic paginated card fixture.

From mobile-nsh, package tests/fixtures/WorkGrid.tsx with the usual Android
build flags and --id io.github.pixeval.tests.workgrid. Install that test APK.
"""
import argparse
import json
from pathlib import Path
import re
import time

from chapter_turns import Device
from navigation_shell import candidate_identity, snapshot


def check(d, languages=False, out=None):
    package = d.package
    assert package in ("io.github.pixeval.tests.workgrid", "io.github.pixeval.tests.uiworkgrid")
    assert d.serial.startswith("emulator-") and d.shell("getprop", "ro.kernel.qemu") == "1"
    def override(key):
        value = re.search(r"Override [^:]+:\s*(\S+)", d.shell("wm", key))
        return value[1] if value else "reset"

    def works(screen=None):
        if screen is None:
            screen = d.screen()
        cards = {int(k.rsplit("-", 1)[1]): rect for k, rect in screen.items()
                 if k.startswith("id:work-card-artwork-")}
        return cards or {int(k[3:]): rect for k, rect in screen.items() if re.fullmatch(r"作品 \d+", k)}

    def swipe_grid(toward_end, duration=300):
        screen = d.wait("id:online-work-grid")
        left, top, right, bottom = screen["id:online-work-grid"]
        height = bottom - top
        target_y = top + int(height * (.81 if toward_end else .22))
        candidates = []
        for x, y, r, b in works(screen).values():
            x, y, r, b = max(x, left), max(y, top), min(r, right), min(b, bottom)
            if r - x < 16 or b - y < 16:
                continue
            start_y = max(y + 6, min(target_y, b - 6))
            candidates.append((abs(target_y - start_y), (x + r) // 2, start_y))
        assert candidates, f"No visible card inside grid {(left, top, right, bottom)}"
        _, x, start_y = min(candidates)
        end_y = top + int(height * (.15 if toward_end else .88))
        d.shell("input", "swipe", str(x), str(start_y), str(x), str(end_y), str(duration))

    def manual_only(screen):
        assert "pages:0 refreshes:0" in screen, "Automatic paging or pulling supplied fixture data"

    def option(label, raw=False):
        # On a phone the localized layout controls can span more than one viewport.
        width, _ = d.input_size()
        for start, end in ((.84, .18), (.18, .84)):
            for _ in range(3):
                screen = d.screen()
                if label in screen and (not raw or label in d.raw_labels()):
                    return screen[label]
                visible = next((v for k, v in screen.items() if k in
                                ("id:work-layout", "id:work-density", "id:work-order")), None)
                if not visible:
                    break
                y = str((visible[1] + visible[3]) // 2)
                d.shell("input", "swipe", str(int(width*start)), y, str(int(width*end)), y, "300")
        raise AssertionError(f"Missing {'native ' if raw else ''}grid option {label!r}")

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
                for label in expected:
                    option(label, raw=True)
        d.tap(option("布局 · 网格"))
        d.choose("瀑布流")
        d.wait("布局 · 瀑布流")
        swipe_grid(True, 270)
        time.sleep(.8)
        before = works()
        assert before and min(before) > 1, before
        d.choose("追加下一页")
        appended = d.wait("id:online-work-grid")
        manual_only(appended)
        assert works(appended) == before, "Appending changed the visible work bounds"
        if out:
            snapshot(d, out, "append-preserved", ids=("online-work-grid",))
        d.tap(option("显示密度 · 标准"))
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
        # Sorting retains the current work. An anchor near the start of source order
        # would put the test at the end of descending order and request another page.
        for _ in range(25):
            seen = works()
            if any(40 <= number <= 65 for number in seen):
                break
            swipe_grid(not seen or max(seen) < 40, 460)
        else:
            raise AssertionError(f"Could not reach a middle anchor before sorting: {seen}")
        d.tap(option("本地排序 · 来源顺序"))
        d.choose("收藏数降序")
        d.wait("本地排序 · 收藏数降序")
        for _ in range(30):
            if 119 in works():
                break
            swipe_grid(False, 200)
        d.choose("作品 119")
        d.wait("已选 119")
        if out:
            snapshot(d, out, "landscape-selected", text="已选 119")
        d.choose("解除屏蔽")
        d.wait("id:work-card-artwork-120")
        # An unobstructed descending grid starts with 120. Take two more swipes
        # toward its start to rule out a partially visible earlier row.
        swipe_grid(False)
        swipe_grid(False)
        final = d.wait("id:work-card-artwork-120")
        manual_only(final)
        assert max(works(final)) == 120, f"Manual append did not leave exactly 120 works: {works(final)}"
        if out:
            snapshot(d, out, "manual-count", ids=("work-card-artwork-120",), text="pages:0 refreshes:0")
        print(d.serial, "100 + 20 cards; identical append bounds, density and hidden-author filter survived rotation; selected 119")
        return {"append_bounds": before, "compact": compact, "unblocked_visible": visible,
                "landscape_visible": rotated, "selected": 119, "highest_unfiltered_id": 120, "automatic_pages": 0}
    except Exception:
        if out:
            snapshot(d, out, "failure")
        raise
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
        if args.output and not args.apk:
            parser.error("--output requires --apk")
        report = candidate_identity(device, args.apk) if args.apk else {}
        out = args.output / ("api-"+report["api"]) if args.output else None
        if out:
            out.mkdir(parents=True, exist_ok=True)
        try:
            report.update(check(device, args.languages, out), status="passed", languages=args.languages)
        except Exception as error:
            report.update(status="failed", error=str(error))
            raise
        finally:
            if out:
                (out / "component.json").write_text(json.dumps(report, indent=2)+"\n", encoding="utf-8")
