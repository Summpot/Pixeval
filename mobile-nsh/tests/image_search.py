"""Verify that Android's document picker selects a picture before SauceNAO submission."""
import argparse
import json
import re
import subprocess
import tempfile
import time
import uuid
from pathlib import Path
from PIL import Image
from chapter_turns import Device, PACKAGE, open_more, reveal
from diagnostic_share import build


def open_tool(device):
    device.shell("am", "start", "-S", "-W", "-n", device.package + "/com.longbridge.nsh.AppActivity")
    home = device.wait("id:home-account")
    if "id:home-guest" in home:
        device.tap(reveal(device, "id:home-image-search"))
    else:
        open_more(device)
        device.tap(reveal(device, "id:more-ImageSearch"))
    device.wait("id:image-select-card")


def check_external(device, clipboard, evidence=None):
    sender = "io.github.pixeval.tests.imagesender"
    if "package:" + sender in device.shell("pm", "list", "packages", sender).splitlines():
        raise RuntimeError("The sender fixture is already installed")
    with tempfile.TemporaryDirectory() as tmp:
        out = evidence or Path(tmp)
        out.mkdir(parents=True, exist_ok=True)
        device.adb("install", "-t", str(build(Path(tmp), "image-sender")))
        try:
            if clipboard:
                open_tool(device)
                def paste(text=False, grant=False):
                    device.shell("am", "start", "-W", "-n", sender + "/.Copy", "--es", "target", device.package,
                                 "--ez", "text", str(text).lower(), "--ez", "grant", str(grant).lower())
                    device.choose("Copy test clip")
                    device.choose("粘贴图片")
                legacy = int(device.shell("getprop", "ro.build.version.sdk")) == 26
                if legacy:
                    # This Android 8 system refuses to forward a private provider's permission.
                    paste()
                    device.wait("剪贴板没有可读取的图片")
                paste(grant=legacy)
                device.wait("剪贴板图片", "发送图片并检索")
                from home_rail import logical_image
                from navigation_shell import bounds, snapshot
                def preview(name):
                    reveal(device, "id:image-selection-preview")
                    nodes, _ = snapshot(device, out, name, ids=("image-selection-preview",))
                    box = bounds(nodes["image-selection-preview"])
                    crop = logical_image(device, (out / (name+".png")).read_bytes()).crop(box)
                    cx, cy = crop.width // 2, crop.height // 2
                    center = crop.crop((cx-5, cy-5, cx+5, cy+5))
                    assert all(max(abs(a-b) for a,b in zip(rgb, (220,30,10))) <= 6 for rgb in center.getdata())
                    return center.tobytes()
                previous = preview("clipboard-image")
                paste(text=True)
                device.wait("剪贴板没有可读取的图片", "剪贴板图片")
                assert preview("clipboard-text-retained-image") == previous
                device.choose("发送图片并检索")
                device.wait("请填写 SauceNAO API 密钥", "剪贴板图片")
                print(device.serial, "pasted an external private PNG URI; a later text clip retained the selection;",
                      "sender granted read access after a refused clip" if legacy else "system forwarded the URI grant")
                return
            device.shell("am", "force-stop", PACKAGE)
            for _ in range(2):
                device.shell("am", "start", "-n", sender + "/.Send", "--es", "target", device.package)
                device.wait("系统分享的图片", "发送图片并检索")
                device.choose("发送图片并检索")
                device.wait("请填写 SauceNAO API 密钥")
                device.shell("input", "keyevent", "4")
                device.wait("账号 · 本地访客", "更多")
        finally:
            device.adb("uninstall", sender)
    print(device.serial, "external app shared its private image by URI grant on cold and warm starts")


def check(device, share=False, clipboard=False, evidence=None, keep_selection=False):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated Android emulator")
    if share or clipboard:
        check_external(device, clipboard, evidence)
        return
    name = "nsh-image-search-" + uuid.uuid4().hex[:8] + ".png"
    remote = "/sdcard/Download/" + name
    with tempfile.TemporaryDirectory() as tmp:
        source = Path(tmp) / name
        colors = [(220, 30, 10), (26, 130, 206)]
        picture = Image.new("RGB", (400, 240), colors[0])
        picture.paste(colors[1], (200, 0, 400, 240))
        picture.save(source)
        device.adb("push", str(source), remote)
    try:
        device.shell("am", "broadcast", "-a", "android.intent.action.MEDIA_SCANNER_SCAN_FILE", "-d", "file://" + remote)
        deadline = time.monotonic() + 35
        row = None
        while not row and time.monotonic() < deadline:
            images = device.shell("content", "query", "--uri", "content://media/external/images/media", "--projection", "_id:_display_name")
            row = re.search(r"_id=(\d+), _display_name=" + re.escape(name), images)
            if not row:
                time.sleep(.5)
        if not row:
            raise RuntimeError("MediaStore did not index the image fixture")
        open_tool(device)
        device.choose("发送图片并检索")
        device.wait("请填写 SauceNAO API 密钥")
        device.choose("选择图片")
        def image_entry(screen):
            return next((box for text, box in screen.items() if text == name or text.startswith(name + ",")), None)
        picker = device.wait("Show roots")
        if not image_entry(picker) and "Images in Downloads" not in picker:
            device.choose("Show roots")
            drawer = device.wait("Open from", "Downloads")
            device.tap(drawer["Downloads"])
        deadline = time.monotonic() + 35
        while time.monotonic() < deadline:
            bounds = image_entry(device.screen())
            if bounds:
                device.tap(bounds)
                break
        device.wait(name, "发送图片并检索")
        device.choose("选择图片")
        device.wait("Show roots")
        device.shell("input", "keyevent", "4")
        device.wait(name, "已取消选择")
        from home_rail import logical_image
        from navigation_shell import bounds, snapshot
        with tempfile.TemporaryDirectory() as temp:
            out = evidence or Path(temp)
            out.mkdir(parents=True, exist_ok=True)
            reveal(device, "id:image-selection-preview")
            nodes, _ = snapshot(device, out, "selection", ids=("image-selection-preview", "image-selection-clear"))
            assert "sauce-key" not in nodes, "Key editor must start collapsed"
            box = bounds(nodes["image-selection-preview"])
            crop = logical_image(device, (out / "selection.png").read_bytes()).crop(box)
            palette = crop.getcolors(crop.width * crop.height)
            fractions = [sum(n for n, rgb in palette if max(abs(a-b) for a,b in zip(rgb, color)) <= 6)
                         / (crop.width * crop.height) for color in colors]
            assert min(fractions) >= .12, (box, fractions)
            (out / "thumbnail.json").write_text(json.dumps({"serial":device.serial,"bounds":box,
                "fixture_size":[400,240],"colors":colors,"fractions":fractions}, indent=2), encoding="utf-8")
            if not keep_selection:
                device.tap(reveal(device, "id:image-selection-clear"))
                nodes, labels = snapshot(device, out, "cleared", ids=("image-select-card",), text="选择图片")
                assert "image-selection-preview" not in nodes and "image-selection-clear" not in nodes and name not in labels
        print(device.serial, "picker image matched both fixture colors after cancelling the second picker")
    finally:
        device.shell("rm", "-f", remote)
        device.shell("am", "broadcast", "-a", "android.intent.action.MEDIA_SCANNER_SCAN_FILE", "-d", "file://" + remote)


def check_saved_key(serial, apk):
    from export_folder import fresh_profile
    with fresh_profile(serial, apk, "io.github.pixeval.tests.saucekey") as device:
        def open_page():
            open_tool(device)
            device.wait("发送图片并检索")

        open_page()
        token = "fixture" + uuid.uuid4().hex
        device.tap(reveal(device, "id:image-key-toggle"))
        device.tap(reveal(device, "id:sauce-key"))
        device.shell("input", "text", token)
        device.shell("input", "keyevent", "4")
        device.tap(reveal(device, "将密钥存入系统凭据库"))
        device.wait("此资料已保存密钥")
        open_page()
        device.wait("此资料已保存密钥")
        device.choose("发送图片并检索")
        device.wait("请先选择图片")
        # Only inspect this new test application's own storage. Never read real credentials.
        root = "/data/user/0/" + device.package
        cmd = ["adb", "-s", serial, "shell", "grep", "-rlF", token, root + "/shared_prefs", device.data_root + "/profile"]
        found = subprocess.run(cmd, capture_output=True, timeout=30)
        assert found.returncode == 1 and not found.stdout and not found.stderr, "plaintext secret or storage check failure"
        device.tap(reveal(device, "id:image-key-toggle"))
        device.tap(reveal(device, "移除此资料的密钥"))
        deadline = time.monotonic() + 20
        while time.monotonic() < deadline:
            screen = device.screen()
            if "发送图片并检索" in screen and "此资料已保存密钥" not in screen:
                break
        else:
            raise AssertionError("The saved key remained visible after removal")
        open_page()
        device.choose("发送图片并检索")
        device.wait("请填写 SauceNAO API 密钥")
        print(serial, "saved, restarted and removed a synthetic guest key; no plaintext in preferences or profile")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--evidence", type=Path)
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--share", action="store_true")
    source.add_argument("--clipboard", action="store_true")
    source.add_argument("--vault-apk", help="test key persistence in a fresh isolated package")
    args = parser.parse_args()
    if args.vault_apk:
        check_saved_key(args.serial, args.vault_apk)
    else:
        check(Device(args.serial), args.share, args.clipboard, args.evidence)
