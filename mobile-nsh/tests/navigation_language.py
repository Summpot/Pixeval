"""Switch among Pixeval's four languages and verify the real navigation labels after restart."""
import argparse
import xml.etree.ElementTree as ET
from chapter_turns import Device, PACKAGE, reveal


LANGUAGES = {
    "English": ("Use device language", "Navigate to Search", "More"),
    "Français": ("Langue de l’appareil", "Aller à la rubrique « Recherche »", "Plus"),
    "Русский": ("Язык устройства", "Открыть раздел «Поиск»", "Ещё"),
    "简体中文": ("跟随系统", "导航 · 搜索", "更多"),
}


SHELL = {
    "English": ("Download queue", "Download settings"),
    "Français": ("File de téléchargement", "Paramètres des téléchargements"),
    "Русский": ("Очередь загрузок", "Настройки загрузки"),
    "简体中文": ("普通下载", "下载设置"),
}

FILES = {
    "English": "Download path pattern",
    "Français": "Modèle du chemin de téléchargement",
    "Русский": "Шаблон пути загрузки",
    "简体中文": "下载路径宏",
}

REQUEST = {
    "English": ("API request settings", "Request interval", "Image mirror host"),
    "Français": ("Paramètres des requêtes API", "Intervalle entre requêtes", "Hôte du miroir d’images"),
    "Русский": ("Настройки запросов API", "Интервал между запросами", "Сервер зеркала изображений"),
    "简体中文": ("API 请求设置", "请求冷却时间", "图片镜像主机"),
}


def check(d):
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated emulator")
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"

    def help_page(language=None):
        d.shell("am", "start", "-S", "-W", "-n", activity)
        d.choose("更多")
        d.tap(reveal(d, "导航 · 设置"))
        if language:
            settings = SHELL[language][1]
            reveal(d, settings)
            assert settings in raw_labels()
            d.choose(settings)
            reveal(d, FILES[language])
            assert FILES[language] in raw_labels()
            d.shell("input", "keyevent", "4")
            api, cooldown, mirror = REQUEST[language]
            d.tap(reveal(d, api))
            reveal(d, mirror)
            assert {cooldown, mirror} <= raw_labels()
            d.shell("input", "keyevent", "4")
        d.tap(reveal(d, "使用帮助"))
        return reveal(d, *LANGUAGES, *(labels[0] for labels in LANGUAGES.values()))

    def raw_labels():
        d.screen()
        root = ET.fromstring(d.adb("exec-out", "cat", "/data/local/tmp/pixeval-chapter-window.xml"))
        return {label for n in root.iter("node") if n.get("package") == PACKAGE
                for label in (n.get("text"), n.get("content-desc")) if label}

    button = help_page()
    original = next((name for name in LANGUAGES if name in raw_labels()), None)
    try:
        for name, (_, nav, more) in LANGUAGES.items():
            d.tap(button)
            d.choose(name)
            d.wait(name)
            d.shell("am", "start", "-S", "-W", "-n", activity)
            d.wait(nav, more)
            actual = raw_labels()
            assert nav in actual and more in actual, (nav, more, actual)
            queue = SHELL[name][0]
            reveal(d, queue)
            assert queue in raw_labels()
            button = help_page(name)
            print(d.serial, name, nav, queue, SHELL[name][1], flush=True)
    finally:
        button = help_page()
        d.tap(button)
        if original:
            d.choose(original)
        else:
            d.tap(reveal(d, *(labels[0] for labels in LANGUAGES.values())))
        d.shell("input", "keyevent", "4")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
