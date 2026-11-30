"""Exercise persisted Android directory grants with a newly created emulator-only folder."""
import argparse
from contextlib import contextmanager
import hashlib
import json
import time
import uuid
import zipfile
import queue_files
import folder_downloads
from chapter_turns import Device
from navigation import reveal


def check(d, queue=False, automatic=False):
    if not d.serial.startswith("emulator-") or d.shell("getprop","ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated emulator")
    name = "pixeval-tree-" + uuid.uuid4().hex[:8]
    root = "/sdcard/Documents/" + name
    activity = d.package + "/com.longbridge.nsh.AppActivity"

    def open_settings(label):
        d.shell("am","start","-S","-W","-n",activity)
        d.choose("更多")
        d.tap(reveal(d,"导航 · 设置"))
        d.tap(reveal(d,label))

    def choose_entry(screen, text):
        return next((v for k,v in screen.items() if k==text or k.startswith(text+",")),None)

    def picker_page():
        deadline = time.monotonic() + 35
        while time.monotonic() < deadline:
            screen = d.screen()
            if "Show roots" in screen or "New folder" in screen or "Sort by..." in screen:
                return screen
        raise RuntimeError("DocumentsUI did not appear: " + str(list(screen)))

    def select_folder(target):
        screen = picker_page()
        if int(d.shell("getprop","ro.build.version.sdk"))<=28:
            d.choose("More options")
            options=d.screen()
            if "Show internal storage" in options:d.tap(options["Show internal storage"])
            else:d.shell("input","keyevent","4")
            screen = picker_page()
        if "Show roots" in screen:
            d.choose("Show roots")
            screen=d.screen()
            model=d.shell("getprop","ro.product.model")
            storage=next((v for k,v in screen.items() if k==model or "internal storage" in k.lower()
                          or "sdk" in k.lower() or k.startswith("Pixel ")),None)
            if not storage:
                storage=next((v for k,v in screen.items() if k in {"Internal shared storage","Android SDK built for x86_64"}),None)
            if not storage:raise RuntimeError("Internal storage missing: "+str(list(screen)))
            d.tap(storage)
        else:
            # Some API 37 images start at the volume root and omit the drawer.
            # Back ascends if DocumentsUI reopened the last selected directory.
            for _ in range(6):
                if "Documents" in d.screen():break
                d.shell("input","keyevent","4")
                screen = picker_page()
        d.tap(reveal(d,"Documents"))
        screen=d.screen()
        entry=choose_entry(screen,target)
        if not entry:entry=reveal(d,target)
        d.tap(entry)
        deadline=time.monotonic()+30
        while time.monotonic()<deadline:
            screen=d.screen()
            if "存到授权目录" in screen:return
            button=next((v for k,v in screen.items() if k.lower() in {"use this folder","select","allow"}
                         or k.upper().startswith("SELECT ")),None)
            if button:d.tap(button)
        raise RuntimeError("Directory grant did not complete: "+str(list(screen)))

    def cancel_picker():
        # DocumentsUI can reopen the last tree several levels deep. Back
        # ascends each directory before cancelling the picker activity.
        for _ in range(8):
            screen=d.screen()
            if "存到授权目录" in screen:return
            if "Show roots" in screen or "New folder" in screen or "Sort by..." in screen:d.shell("input","keyevent","4")
            else:time.sleep(.3)
        d.wait("存到授权目录")

    def digest(filename):
        return d.shell("sha256sum","'"+root+"/"+filename+"'").split()[0]

    open_settings("下载设置")
    # Refuse to replace a previous grant if the test device is being reused.
    reveal(d,"尚未选择导出目录")
    if automatic:
        for table in ("DownloadHistoryEntry", "SubscriptionDownloadHistoryEntry"):
            rows = d.shell("sqlite3", d.data_root+"/profile/pixeval.db", "'SELECT count(*) FROM "+table+";'")
            if rows != "0":
                raise RuntimeError("Automatic saving requires a fresh test profile without existing downloads")
    d.shell("mkdir","-p","/sdcard/Documents")
    d.shell("mkdir",root)
    # Leave an existing file with exactly the producer's display name.
    d.shell("touch",root+"/settings.yaml")
    open_settings("设置迁移")
    d.choose("存到授权目录")
    picker_page()
    cancel_picker()
    assert d.shell("ls","-1",root)=="settings.yaml"
    d.choose("存到授权目录")
    select_folder(name)
    first="settings (2).yaml"
    second="settings (3).yaml"
    d.wait(f"已保存到 {name} · {first}")
    open_settings("设置迁移")
    d.choose("存到授权目录")
    d.wait(f"已保存到 {name} · {second}")
    assert digest("settings.yaml")==hashlib.sha256(b"").hexdigest()
    assert digest(first)==digest(second)!=digest("settings.yaml")
    if queue:
        queue_files.check(d, (root, name))
    if automatic:
        open_settings("下载设置")
        preferred = reveal(d, "同名文件 · 保留", "同名文件 · 覆盖")
        previous_keep = "同名文件 · 保留" in d.screen()
        if previous_keep:
            d.tap(preferred)
            d.choose("覆盖已有文件")
            d.tap(reveal(d,"保存下载设置"))
            reveal(d,"已保存下载设置")
        try:
            d.tap(reveal(d,"自动保存队列成品"))
            d.choose("取消")
            d.tap(reveal(d,"自动保存队列成品"))
            d.choose("启用自动保存")
            reveal(d,"关闭队列自动保存")
            queue_files.check(d, automatic_root=root)
            folder_downloads.check(d, export_root=root)
        finally:
            open_settings("下载设置")
            d.tap(reveal(d,"关闭队列自动保存"))
            reveal(d,"自动保存队列成品")
            if previous_keep:
                d.tap(reveal(d,"同名文件 · 覆盖"))
                d.choose("保留已有文件")
                d.tap(reveal(d,"保存下载设置"))
                reveal(d,"已保存下载设置")
    # Moving the test-owned directory outside Pixeval invalidates its provider
    # document ID. Confirm recovery without deleting or recreating the source.
    moved=name+"-moved"
    destination="/sdcard/Documents/"+moved
    if d.shell("sh","-c",f"'test ! -e {destination} && echo available'")!="available":
        raise RuntimeError("Reserved recovery directory already exists")
    d.shell("mv",root,destination)
    root=destination
    open_settings("下载设置")
    reveal(d,"导出目录 · "+name+"（请重新授权）")
    open_settings("设置迁移")
    d.choose("存到授权目录")
    select_folder(moved)
    third="settings (4).yaml"
    d.wait(f"已保存到 {moved} · {third}")
    assert digest("settings.yaml")==hashlib.sha256(b"").hexdigest()
    assert digest(first)==digest(second)==digest(third)
    open_settings("下载设置")
    reveal(d,"导出目录 · "+moved)
    d.tap(reveal(d,"解除此资料的目录授权"))
    reveal(d,"尚未选择导出目录")
    open_settings("设置迁移")
    d.choose("存到授权目录")
    picker_page()
    cancel_picker()
    for file in ("settings.yaml",first,second,third):
        d.shell("rm","-f","'"+root+"/"+file+"'")
    d.shell("rmdir",root)
    print(d.serial,"cancel and restart preserved files; a moved tree required reauthorization; three exports matched")


@contextmanager
def fresh_profile(serial, apk, package):
    if not package.startswith("io.github.pixeval.tests."):
        raise ValueError("The package must be an isolated test application")
    d = Device(serial, package)
    assert serial.startswith("emulator-") and d.shell("getprop", "ro.kernel.qemu") == "1"
    with zipfile.ZipFile(apk) as candidate:
        assert json.loads(candidate.read("assets/nsh/app.json"))["id"] == package
    if d.shell("pm", "list", "packages", package):
        raise RuntimeError("The fresh-profile fixture is already installed")
    assert "Success" in d.adb("install", str(apk))
    try:
        yield d
    finally:
        d.adb("uninstall", package)


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--queue", action="store_true", help="also export a completed task twice under its relative download path")
    parser.add_argument("--automatic", action="store_true", help="test automatic publication on a fresh empty guest profile")
    parser.add_argument("--fresh-apk", help="install a separate io.github.pixeval.tests.autotree package and check automatic publication")
    args = parser.parse_args()
    if args.fresh_apk:
        with fresh_profile(args.serial, args.fresh_apk, "io.github.pixeval.tests.autotree") as device:
            check(device, automatic=True)
    else:
        check(Device(args.serial), args.queue, args.automatic)
