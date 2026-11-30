"""Read four localized offline help topics and restore device language on a test emulator."""
import argparse
from chapter_turns import Device, PACKAGE, reveal


LANGUAGE = ["跟随系统", "Use device language", "Langue de l’appareil", "Язык устройства"]


def open_help(device):
    device.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
    device.wait("本地作品流")
    width, height = device.screenshot().size
    for _ in range(12):
        screen = device.screen()
        if "使用帮助" in screen:
            device.tap(screen["使用帮助"])
            return
        device.shell("input", "swipe", str(width // 2), str(height * 3 // 4),
                     str(width // 2), str(height // 3), "300")
    raise RuntimeError("Could not find help in the library")


def run(device):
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

    try:
        change("Français")
        device.choose("Exemples de filtres")
        device.choose("Syntaxe des filtres")
        device.wait("Expression", "Œuvres retenues")
        change("Русский")
        device.wait("Синтаксис фильтров")
        open_help(device)
        device.wait("Примеры фильтров")
        change("English")
        device.choose("Filter examples")
        device.choose("Subscriptions")
        device.wait("Subscriptions")
        change("简体中文")
        device.wait("订阅下载")
    finally:
        open_help(device)
        change(original)
    print(device.serial, "four offline help languages, French filter syntax, restart and original language restored")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    run(Device(parser.parse_args().serial))
