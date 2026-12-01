"""Read four localized offline help topics and restore device language on a test emulator."""
import argparse
from pathlib import Path
from chapter_turns import Device, PACKAGE, reveal, open_settings
from section_evidence import capture_sections


LANGUAGE = ["跟随系统", "Use device language", "Langue de l’appareil", "Язык устройства"]


def open_help(device):
    device.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
    open_settings(device)
    device.tap(reveal(device, "使用帮助"))


def run(device, evidence=None):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated Android emulator")
    open_help(device)
    names = ["Français", "Русский", "English", "简体中文"]
    screen = device.screen()
    original = next((name for name in names if name in screen), None)

    def change(name):
        device.tap(reveal(device, *names, *LANGUAGE))
        if name:
            device.choose(name)
        else:
            device.tap(reveal(device, *LANGUAGE))

    def capture(topic, tag=None):
        capture_sections(device, evidence, "help-topic-", ("simple-filters", "filters", "macros", "subscriptions"), topic, tag=tag)

    try:
        change("Français")
        device.choose("Syntaxe des filtres")
        capture("filters")
        device.wait("Expression", "Œuvres retenues")
        change("Русский")
        device.wait("Синтаксис фильтров")
        capture("filters", "ru")
        open_help(device)
        device.wait("Примеры фильтров")
        capture("simple-filters", "ru-restarted")
        change("English")
        device.choose("Subscriptions")
        capture("subscriptions")
        device.wait("Add a source")
        change("简体中文")
        device.wait("订阅下载")
        capture("subscriptions", "zh")
    finally:
        open_help(device)
        change(original)
    print(device.serial, "four offline help languages, French filter syntax, restart and original language restored")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    run(Device(args.serial), args.evidence)
