"""Open the navigation editor and its menu with Tab and Enter on a tablet-sized Android AVD."""
import argparse
import re
from navigation import editor_snapshot
import xml.etree.ElementTree as ET
from chapter_turns import Device, PACKAGE, navigation_alias, reveal


def check(d):
    assert d.serial.startswith("emulator-") and d.shell("getprop", "ro.kernel.qemu") == "1"
    def override(key):
        value = re.search(r"Override [^:]+:\s*(\S+)", d.shell("wm", key))
        return value[1] if value else "reset"

    def tab_until(matches):
        seen = []
        for _ in range(30):
            d.shell("input", "keyevent", "KEYCODE_TAB")
            d.screen()
            root = ET.fromstring(d.adb("exec-out", "cat", "/data/local/tmp/pixeval-chapter-window.xml"))
            for node in root.iter("node"):
                if node.get("focused") != "true":
                    continue
                # Android exposes the native menu button as a spinner or view;
                # a text-only Button places its label on a child instead.
                children = node.iter("node") if node.get("class") == "android.widget.Button" else [node]
                for child in children:
                    for value in (child.get("content-desc"), child.get("text")):
                        if value:
                            label = navigation_alias(value)
                            seen.append(label)
                            if matches(label):
                                return label
        raise AssertionError(f"No matching keyboard focus in {seen}")

    size, density = override("size"), override("density")
    try:
        d.shell("wm", "density", "160")
        d.shell("wm", "size", "1180x820")
        d.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
        d.choose("更多")
        d.tap(reveal(d, "导航 · 设置"))
        d.wait("自定义导航")
        tab_until(lambda label: label == "自定义导航")
        d.shell("input", "keyevent", "KEYCODE_ENTER")
        row = tab_until(lambda label: label.startswith("编排 · "))
        initial_y = d.wait(row)[row][1]
        d.shell("input", "keyevent", "KEYCODE_ENTER")
        reveal(d, "下移", "上移", "移除")
        editor_snapshot(d, "keyboard-menu")
        d.shell("input", "keyevent", "KEYCODE_BACK")
        d.wait(row)
        tab_until(lambda label: label == row)
        d.shell("input", "keyevent", "KEYCODE_ENTER")
        tab_until(lambda label: label in {"上移", "下移"})
        d.shell("input", "keyevent", "KEYCODE_ENTER")
        assert d.wait(row)[row][1] != initial_y, "The selected navigation item did not move"
        editor_snapshot(d, "keyboard-moved")
        d.shell("input", "keyevent", "KEYCODE_BACK")
        d.wait("API 请求设置", "自定义导航")
        tab_until(lambda label: label == "自定义导航")
        d.shell("input", "keyevent", "KEYCODE_ENTER")
        assert d.wait(row)[row][1] == initial_y, "Leaving the editor saved a draft move"
        print(d.serial, "tablet keyboard focused the navigation editor and", row,
              "and moved it in a draft, then discarded the change")
    finally:
        d.shell("wm", "size", size)
        d.shell("wm", "density", density)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
