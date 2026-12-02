"""Switch among Pixeval's four languages and verify the real navigation labels after restart."""
import argparse
import re
import time
import uuid
from pathlib import Path
from chapter_turns import Device, PACKAGE, open_discovery, open_downloads, open_search, open_settings, reveal
from navigation_shell import snapshot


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


READER = {
    "English": ("Open table of contents", "Export novel", "Choose text font", "Font size"),
    "Français": ("Ouvrir le sommaire", "Exporter le roman", "Choisir la police du texte", "Taille du texte"),
    "Русский": ("Открыть оглавление", "Экспортировать роман", "Выбрать шрифт текста", "Размер шрифта"),
    "简体中文": ("打开小说目录", "导出小说", "选择正文字体", "字号"),
}

CARDS = {
    "English": ("Recommended works", "Edit parameters"),
    "Français": ("Œuvres recommandées", "Modifier les paramètres"),
    "Русский": ("Рекомендуемые работы", "Изменить параметры"),
    "简体中文": ("推荐作品", "编辑参数"),
}

IMAGE_SEARCH = {
    "English": ("Send image and search", "Enter a SauceNAO API key", "Paste image"),
    "Français": ("Envoyer l’image et rechercher", "Saisissez une clé API SauceNAO", "Coller une image"),
    "Русский": ("Отправить изображение и найти", "Введите ключ API SauceNAO", "Вставить изображение"),
    "简体中文": ("发送图片并检索", "请填写 SauceNAO API 密钥", "粘贴图片"),
}

ACCOUNT = {
    "English": ("Sign in to Pixiv in a browser", "Sign in with a refresh token"),
    "Français": ("Se connecter à Pixiv dans un navigateur", "Se connecter avec un jeton d’actualisation"),
    "Русский": ("Войти в Pixiv через браузер", "Войти с помощью токена обновления"),
    "简体中文": ("使用浏览器登录 Pixiv", "使用 Refresh Token 登录"),
}


SEARCH = {
    "English": ("Keyword or ID", "Search filters", "Sort order", "Popularity · Premium", "Sorting by popularity requires Pixiv Premium"),
    "Français": ("Mot-clé ou ID", "Filtres de recherche", "Ordre de tri", "Popularité · Premium", "Le tri par popularité nécessite Pixiv Premium"),
    "Русский": ("Ключевое слово или ID", "Фильтры поиска", "Сортировка", "Популярность · Premium", "Для сортировки по популярности нужен Pixiv Premium"),
    "简体中文": ("关键词或 ID", "搜索条件", "排序", "人气 · Premium", "按人气排序需要 Pixiv Premium"),
}


DISCOVERY = {
    "English": ("Work source", "Rankings", "Monthly", "Private bookmarks", "Untagged", "Bookmark visibility · Private", "Bookmark tag · Untagged"),
    "Français": ("Source des œuvres", "Classements", "Mensuel", "Favoris privés", "Sans tag", "Visibilité des favoris · Privé", "Tag de favori · Sans tag"),
    "Русский": ("Источник работ", "Рейтинги", "За месяц", "Скрытые закладки", "Без тегов", "Видимость закладок · Скрыто", "Тег закладки · Без тегов"),
    "简体中文": ("作品来源", "排行榜", "月榜", "私密收藏", "未分类", "收藏可见性 · 私密", "收藏标签 · 未分类"),
}


def discovery_chip(d, label):
    """Reveal a real option in the horizontally scrolling discovery toolbar."""
    for start, end in ((.83, .17), (.17, .83)):
        for _ in range(4):
            screen = d.wait("id:discover-options")
            left, top, right, bottom = screen["id:discover-options"]
            target = screen.get(label)
            if target and target[2] - target[0] >= 24 and left <= target[0] < target[2] <= right:
                return target
            y = str((top + bottom) // 2)
            d.shell("input", "swipe", str(round(left + (right-left)*start)), y,
                    str(round(left + (right-left)*end)), y, "330")
    raise AssertionError(f"Missing discovery option {label!r} in {list(screen)}")


def enter_text(d, field, value):
    d.choose("id:" + field)
    d.shell("input", "text", value)
    d.wait(value)
    if "mInputShown=true" in d.shell("dumpsys", "input_method"):
        d.shell("input", "keyevent", "4")


def check(d, reader=False, cards=False, image_search=False, account=False, search=False, discovery=False, works=False, management=False, evidence=None):
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated emulator")
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"
    def help_page(language=None):
        d.shell("am", "start", "-S", "-W", "-n", activity)
        open_settings(d)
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
            for selector, localized in (("request-cooldown", cooldown), ("image-mirror", mirror)):
                reveal(d, "id:" + selector)
                assert localized in raw_labels(), (language, selector, localized)
            d.shell("input", "keyevent", "4")
        d.tap(reveal(d, "使用帮助"))
        return reveal(d, "id:help-language")

    raw_labels = d.raw_labels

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
            if evidence:
                evidence.mkdir(parents=True, exist_ok=True)
                snapshot(d, evidence, name + "-home", ids=("home-account", "nav-tab-Search", "nav-tab-More"), text=nav)
            queue = SHELL[name][0]
            open_downloads(d)
            reveal(d, queue)
            assert queue in raw_labels()
            if management:
                field, submit, invalid, unblock = {
                    "English": ("Author UID", "Block author", "Enter a positive whole-number UID", "Unblock"),
                    "Français": ("UID de l’auteur", "Bloquer l’auteur", "Saisissez un UID entier positif", "Débloquer"),
                    "Русский": ("UID автора", "Заблокировать автора", "Введите положительный целочисленный UID", "Разблокировать"),
                    "简体中文": ("作者 UID", "添加屏蔽", "请输入有效的正整数 UID", "解除屏蔽"),
                }[name]
                d.shell("am", "start", "-S", "-W", "-n", activity)
                open_settings(d)
                d.tap(reveal(d, "屏蔽作者"))
                assert field in raw_labels()
                enter_text(d, "blocked-uid", "0")
                d.choose(submit)
                d.wait(invalid)
                assert invalid in raw_labels()
                # Opening a new form clears the invalid input while exercising a new list read.
                d.shell("input", "keyevent", "4")
                d.tap(reveal(d, "屏蔽作者"))
                uid = str((1 << 53) + 1 + 2 * int(uuid.uuid4().hex[:8], 16))
                enter_text(d, "blocked-uid", uid)
                d.choose(submit)
                undo = unblock + " " + uid
                d.wait("UID · " + uid, undo)
                assert undo in raw_labels()
                d.choose(undo)
                deadline = time.monotonic() + 15
                while time.monotonic() < deadline:
                    labels = raw_labels()
                    if field in labels and submit in labels and "UID · " + uid not in labels:
                        break
                else:
                    raise AssertionError(f"The new block for {uid} remained after one activation")
                print(d.serial, name, "validated, added and removed one local author UID", flush=True)
            if works:
                labels = {
                    "English": ("Open link", "Unrecognized Pixiv work, user or series link", "Sign in to view this item", "Rotate 90° clockwise", "Flip horizontally"),
                    "Français": ("Ouvrir le lien", "Lien Pixiv d’œuvre, de profil ou de série non reconnu", "Connectez-vous pour voir cet élément", "Pivoter de 90° vers la droite", "Retourner horizontalement"),
                    "Русский": ("Открыть ссылку", "Не удалось распознать ссылку на работу, профиль или серию Pixiv", "Войдите, чтобы просмотреть запись", "Повернуть на 90° по часовой стрелке", "Отразить по горизонтали"),
                    "简体中文": ("打开链接", "无法识别此 Pixiv 作品、用户或系列链接", "登录以查看此条目", "顺时针旋转 90°", "水平镜像"),
                }[name]
                open_link, invalid, sign_in, rotate, mirror = labels
                d.shell("am", "start", "-S", "-W", "-n", activity)
                d.tap(reveal(d, "id:home-open-link"))
                enter_text(d, "pixiv-link", "invalid")
                d.choose(open_link)
                d.wait(invalid)
                assert invalid in raw_labels()
                d.shell("am", "start", "-W", "-a", "android.intent.action.VIEW", "-d", "pixeval://series/novel/91", "-p", PACKAGE)
                d.wait("ID · 91", sign_in)
                assert sign_in in raw_labels()
                from page_gestures import check as comic_gestures
                comic_gestures(d, orientation_labels=(rotate, mirror))
            if reader:
                from text_scale import opened_test_book
                contents, export, font, size = READER[name]
                with opened_test_book(d):
                    chapter = next(int(m[1]) for label in d.wait(contents)
                                   if (m := re.fullmatch(r"目录 · (\d+) / 75", label)))
                    body = {"English": "Page {} text", "Français": "Texte de la page {}",
                            "Русский": "Текст страницы {}", "简体中文": "第 {} 页正文"}[name].format(chapter)
                    d.wait(body)
                    assert {contents, body}.issubset(raw_labels())
                    d.choose(contents)
                    d.wait(export)
                    assert export in raw_labels()
                    d.choose("关闭")
                    d.choose("打开小说排版")
                    reveal(d, font)
                    assert font in raw_labels()
                    reveal(d, size)
                    assert size in raw_labels()
                    d.choose("取消")
            if cards:
                d.shell("am", "start", "-S", "-W", "-n", activity)
                d.choose("id:home-edit")
                d.tap(reveal(d, "id:home-layout-preview"))
                title, edit = CARDS[name]
                reveal(d, title)
                assert title in raw_labels()
                d.shell("am", "start", "-S", "-W", "-n", activity)
                d.choose("id:home-edit")
                d.tap(reveal(d, "编排 · 特辑"))
                reveal(d, edit)
                assert edit in raw_labels()
            if image_search:
                d.shell("am", "start", "-S", "-W", "-n", activity)
                d.tap(reveal(d, "id:home-image-search"))
                submit, error, paste = IMAGE_SEARCH[name]
                reveal(d, paste)
                assert paste in raw_labels()
                reveal(d, "id:image-search-submit")
                assert submit in raw_labels()
                d.choose("id:image-search-submit")
                reveal(d, error)
                assert error in raw_labels()
            if discovery:
                d.shell("am", "start", "-S", "-W", "-n", activity)
                open_discovery(d)
                source, rankings, monthly, private, untagged, visibility, tag = DISCOVERY[name]
                d.tap(discovery_chip(d, "id:discover-source"))
                d.wait(rankings)
                assert rankings in raw_labels()
                d.choose(rankings)
                discovery_chip(d, "id:discover-date")
                d.tap(discovery_chip(d, "id:discover-rank"))
                d.wait(monthly)
                assert monthly in raw_labels()
                d.choose(monthly)
                assert any(label == monthly or label.endswith(" · " + monthly) for label in raw_labels())
                d.tap(discovery_chip(d, "id:discover-source"))
                d.choose("我的收藏")
                d.tap(discovery_chip(d, "收藏可见性 · 公开"))
                d.choose(private)
                d.tap(discovery_chip(d, "收藏标签 · 全部标签"))
                d.choose(untagged)
                for localized in (visibility, tag, source):
                    discovery_chip(d, localized)
                    assert localized in raw_labels(), (name, localized)
            if account:
                d.shell("am", "start", "-S", "-W", "-n", activity)
                d.tap(reveal(d, "账号 · 本地访客"))
                browser, token = ACCOUNT[name]
                reveal(d, browser)
                assert browser in raw_labels()
                reveal(d, token)
                assert token in raw_labels()
            if search:
                d.shell("am", "start", "-S", "-W", "-n", activity)
                open_search(d)
                term, filters, sort, premium, error = SEARCH[name]
                d.wait(term, filters)
                assert {term, filters}.issubset(raw_labels())
                enter_text(d, "search-words", "fox")
                d.tap(reveal(d, filters))
                reveal(d, sort)
                reveal(d, premium)
                assert premium in raw_labels()
                d.choose(premium)
                d.choose("id:search-filter-apply")
                d.choose("搜索关键词")
                d.wait(error)
                assert error in raw_labels()
            button = help_page(name)
            if evidence:
                snapshot(d, evidence, name + "-help", ids=("help-language",), text=name)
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
    parser.add_argument("--reader", action="store_true", help="also open the EPUB contents and typography controls")
    parser.add_argument("--home-cards", action="store_true", help="also check the default feed cards and their editor")
    parser.add_argument("--image-search", action="store_true", help="also check pasting, submission and the missing-key message")
    parser.add_argument("--account", action="store_true", help="check the guest profile's sign-in controls")
    parser.add_argument("--search", action="store_true", help="check guest search filters and the Premium validation message")
    parser.add_argument("--discovery", action="store_true", help="check ranking and private bookmark controls in all four languages")
    parser.add_argument("--works", action="store_true", help="check native link errors, guest details and comic reading gestures in all four languages")
    parser.add_argument("--management", action="store_true", help="validate, add and remove a local author block in all four languages")
    parser.add_argument("--evidence", type=Path, help="save each localized home and help hierarchy and screenshot")
    args = parser.parse_args()
    check(Device(args.serial), args.reader, args.home_cards, args.image_search, args.account, args.search, args.discovery, args.works, args.management, args.evidence)
