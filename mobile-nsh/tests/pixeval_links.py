"""Open a Pixeval series link cold, repeat it warm, and check the guest navigation stack."""
import argparse
import json
import re
import tempfile
import time
import uuid
import xml.etree.ElementTree as ET
from contextlib import nullcontext
from pathlib import Path

from chapter_turns import Device, PACKAGE, reveal
from diagnostic_share import build, choose_recipient
from navigation_shell import candidate_identity, input_value, snapshot
from offline_social import blocked_uids


def outgoing(d):
    recipient = "io.github.pixeval.tests.sharereader"
    if "package:" + recipient in d.shell("pm", "list", "packages", recipient).splitlines():
        raise RuntimeError("Test recipient is already installed")
    with tempfile.TemporaryDirectory() as tmp:
        d.adb("install", str(build(Path(tmp))))
        try:
            for route, path in [("illust/9007199254740993", "artworks/9007199254740993"),
                                ("novel/82", "novel/show.php?id=82"),
                                ("user/39", "users/39"),
                                ("series/novel/91", "novel/series/91")]:
                url = "https://www.pixiv.net/" + path
                d.shell("am", "force-stop", PACKAGE)
                d.shell("am", "start", "-W", "--include-stopped-packages", "-a", "android.intent.action.VIEW",
                        "-c", "android.intent.category.BROWSABLE", "-d", "pixeval://" + route, "-p", PACKAGE)
                d.choose("id:detail-more")
                d.choose("复制链接")
                d.choose("id:detail-more")
                d.choose("分享链接")
                choose_recipient(d)
                d.wait(url)
                assert url in Device(d.serial, recipient).raw_labels(), "Recipient did not receive the exact URL"
                d.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
                d.tap(reveal(d, "打开 Pixiv 链接"))
                d.choose("id:pixiv-link")
                for _ in range(8):
                    d.screen()
                    tree = ET.fromstring(d.adb("exec-out", "cat", "/data/local/tmp/pixeval-chapter-window.xml"))
                    field = tree.find(".//node[@resource-id='pixiv-link']")
                    if field is not None and any(node.get("class") == "android.widget.EditText" and node.get("focused") == "true"
                                                 for node in field.iter("node")):
                        break
                else:
                    raise AssertionError("Pixiv link field did not receive native editor focus")
                d.shell("input", "keyevent", "279")  # KEYCODE_PASTE
                d.wait(url)
                d.shell("input", "keyevent", "4")
                d.choose("打开链接")
                d.wait("ID · " + route.rsplit("/", 1)[1], "登录以查看此条目")
                print(d.serial, "copied, shared and reopened", path, flush=True)
        finally:
            d.adb("uninstall", recipient)


def search_panes(d, out=None, layouts=(("390x844", False), ("1180x820", True)), *, settle_account=False):
    """Keep a 64-bit search target through guest login and both back-stack layouts."""
    def override(key):
        value = re.search(r"Override [^:]+:\s*(\S+)", d.shell("wm", key))
        return value[1] if value else "reset"

    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use a disposable emulator")
    size, density = override("size"), override("density")
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"
    try:
        d.shell("wm", "density", "160")
        for geometry, wide in layouts:
            d.shell("wm", "size", geometry)
            d.shell("am", "start", "-S", "-W", "-n", activity)
            d.tap(reveal(d, "导航 · 搜索"))
            d.wait("关键词或 ID", "登录以查看热门标签和联想")
            target = str((1 << 53) + 1 + 2 * int(uuid.uuid4().hex[:8], 16))
            id_label = "ID · " + target
            d.choose("id:search-words")
            with tempfile.TemporaryDirectory() if out is None else nullcontext(out) as evidence:
                path = Path(evidence)
                snapshot(d, path, geometry+"-focus", ids=("search-words",), focused_search=True)
                for digit in target:
                    d.shell("input", "keyevent", "KEYCODE_"+digit)
                nodes, _ = snapshot(d, path, geometry+"-typed", ids=("search-words",), text=target)
                assert input_value(nodes) == target, "The native search editor lost or duplicated digits"
            if "mInputShown=true" in d.shell("dumpsys", "input_method"):
                d.shell("input", "keyevent", "4")
                until = time.monotonic() + 5
                while "mInputShown=true" in d.shell("dumpsys", "input_method"):
                    if time.monotonic() >= until:
                        raise AssertionError("The keyboard did not close over the search tabs")
                    time.sleep(.1)
            d.choose("id:search-kind-user")
            d.tap(reveal(d, "用户 ID 直达"))
            opened = d.wait(id_label, "登录以查看此条目")
            if out:
                snapshot(d, out, geometry+"-search-detail", ids=("detail-more",), text=id_label)
            if wide:
                assert opened["用户 ID 直达"][2] <= opened[id_label][0]
            else:
                assert "用户 ID 直达" not in opened
            d.choose("登录以查看此条目")
            account_labels = ("当前资料 · 本地访客", "使用浏览器登录 Pixiv", "Refresh Token")
            if settle_account:
                previous = {}
                for frame in range(4):
                    account = d.wait(*account_labels)
                    locations = {label: account[label] for label in account_labels}
                    if out:
                        snapshot(d, out, f"{geometry}-account-{frame}", text=account_labels[0])
                    if previous == locations:
                        break
                    previous = locations
                else:
                    raise AssertionError(f"Account page geometry did not settle: {locations}")
            else:
                d.wait(account_labels[0])
            d.shell("input", "keyevent", "4")
            try:
                d.wait(id_label, "登录以查看此条目")
            except RuntimeError:
                if out:
                    snapshot(d, out, geometry+"-back-failure")
                raise
            if out:
                snapshot(d, out, geometry+"-back-restored", ids=("detail-login", "detail-more"), text=id_label)
            d.shell("input", "keyevent", "4")
            screen = d.wait("用户 ID 直达", "搜索关键词", target)
            assert id_label not in screen
            if wide:
                d.wait("选择作品查看详情")
            d.tap(reveal(d, "管理 · " + target))
            d.choose("删除历史")
            d.shell("input", "keyevent", "4")
            d.wait("账号 · 本地访客", "更多")
            print(d.serial, geometry, "returned to the same search after opening an author ID above 2^53 and guest sign-in", flush=True)
    finally:
        d.shell("wm", "size", size)
        d.shell("wm", "density", density)


def check(device, share_text=False, out=None):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use a disposable Android emulator")
    intent = ("-W", "--include-stopped-packages", "-a", "android.intent.action.VIEW", "-c", "android.intent.category.BROWSABLE",
              "-d", "pixeval://series/novel/91", "-p", PACKAGE)
    device.shell("am", "force-stop", PACKAGE)
    device.shell("am", "start", *intent)
    device.wait("ID · 91", "登录以查看此条目")
    if out:
        snapshot(device, out, "cold-series", ids=("detail-more",), text="ID · 91")
    device.choose("登录以查看此条目")
    device.wait("当前资料 · 本地访客")
    device.shell("am", "start", *intent)
    device.wait("当前资料 · 本地访客")
    device.shell("input", "keyevent", "4")
    device.wait("ID · 91", "登录以查看此条目")
    device.shell("am", "start", *intent)
    device.wait("ID · 91")
    device.shell("input", "keyevent", "4")
    device.wait("账号 · 本地访客", "更多")
    if share_text:
        send = ("--include-stopped-packages", "-a", "android.intent.action.SEND",
                "-t", "text/plain", "-p", PACKAGE, "--es", "android.intent.extra.TEXT")
        device.shell("am", "force-stop", PACKAGE)
        # adb shell receives an already quoted value with the share caption.
        url = "'Pixeval fixture https://www.pixiv.net/en/artworks/82'"
        device.shell("am", "start", *send, url)
        device.wait("ID · 82", "登录以查看此条目")
        device.shell("am", "start", *send, url)
        device.wait("ID · 82")
        device.shell("input", "keyevent", "4")
        device.wait("账号 · 本地访客", "更多")
        device.shell("am", "start", *send, "https://example.invalid/")
        device.wait("无法识别此 Pixiv 作品、用户或系列链接")
        print(device.serial, "cold and repeated text share, caption and unknown URL passed")
    print(device.serial, "cold series link, guest sign-in and duplicate warm deliveries passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--share-text", action="store_true")
    parser.add_argument("--search-panes", action="store_true")
    parser.add_argument("--tablet-back", choices=("quick", "settled"),
                        help="only replay account Back on a 1180×820 tablet, immediately or after two stable layouts")
    parser.add_argument("--outgoing", action="store_true", help="read back outgoing web links in the clipboard and a separate recipient")
    parser.add_argument("--apk", type=Path, help="verify installed APK identity and capture evidence with --output")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    device = Device(args.serial)
    if bool(args.apk) != bool(args.output):
        parser.error("use --apk and --output together")
    if args.tablet_back and (args.share_text or args.search_panes or args.outgoing):
        parser.error("--tablet-back is a standalone diagnostic")
    report = candidate_identity(device, args.apk) if args.apk else {}
    out = args.output / ("api-"+report["api"]) if args.output else None
    if out:
        out.mkdir(parents=True, exist_ok=True)
    report["completed"] = []
    try:
        with blocked_uids(device, [device.package]) if args.apk else nullcontext():
            if args.tablet_back:
                search_panes(device, out, (("1180x820", True),), settle_account=args.tablet_back == "settled")
                report["completed"].append("tablet account back: " + args.tablet_back)
            else:
                check(device, args.share_text, out)
                report["completed"].append("incoming series link and guest back stack")
                if args.share_text:
                    report["completed"].append("incoming shared text")
                if args.search_panes:
                    search_panes(device, out)
                    report["completed"].append("64-bit direct search on phone and tablet")
                if args.outgoing:
                    outgoing(device)
                    report["completed"].append("outgoing links through the system clipboard and local recipient")
        report.update(status="passed", share_text=args.share_text, search_panes=args.search_panes, outgoing=args.outgoing)
    except Exception as error:
        report.update(status="failed", error=str(error))
        raise
    finally:
        if out:
            (out / "links.json").write_text(json.dumps(report, indent=2)+"\n", encoding="utf-8")
