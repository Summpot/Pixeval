"""Read four localized offline help topics and restore device language on a test emulator."""
import argparse
from chapter_turns import Device, PACKAGE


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
    screen = device.screen()
    current = next(label for label in LANGUAGE if label in screen)
    device.choose(current)
    device.choose("Français")
    device.choose("Exemples de filtres")
    device.choose("Syntaxe des filtres")
    device.wait("Langue de cette rubrique · 简体中文")
    device.choose(LANGUAGE[2])
    device.choose("Русский")
    device.wait("Синтаксис фильтров")
    open_help(device)
    device.wait("Примеры фильтров")
    device.choose(LANGUAGE[3])
    device.choose("English")
    device.choose("Filter examples")
    device.choose("Subscriptions")
    device.wait("Subscriptions")
    device.choose(LANGUAGE[1])
    device.choose("简体中文")
    device.wait("订阅下载")
    device.choose(LANGUAGE[0])
    device.choose(LANGUAGE[0])
    print(device.serial, "four help languages, French per-topic fallback and saved language after restart")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    run(Device(parser.parse_args().serial))
