"""Exercise persisted Android directory grants with a newly created emulator-only folder."""
import argparse
import hashlib
import time
import uuid
import queue_files
from chapter_turns import Device, PACKAGE
from navigation import reveal


def check(d, queue=False):
    if not d.serial.startswith("emulator-") or d.shell("getprop","ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated emulator")
    name = "pixeval-tree-" + uuid.uuid4().hex[:8]
    root = "/sdcard/Documents/" + name
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"
    d.shell("mkdir","-p",root)
    # Leave an existing file with exactly the producer's display name.
    d.shell("touch",root+"/settings.yaml")

    def open_settings(label):
        d.shell("am","start","-S","-W","-n",activity)
        d.choose("更多")
        d.tap(reveal(d,"导航 · 设置"))
        d.tap(reveal(d,label))

    def choose_entry(screen, text):
        return next((v for k,v in screen.items() if k==text or k.startswith(text+",")),None)

    def select_folder(target):
        d.wait("Show roots")
        if int(d.shell("getprop","ro.build.version.sdk"))<=28:
            d.choose("More options")
            options=d.screen()
            if "Show internal storage" in options:d.tap(options["Show internal storage"])
            else:d.shell("input","keyevent","4")
        d.choose("Show roots")
        screen=d.screen()
        model=d.shell("getprop","ro.product.model")
        storage=next((v for k,v in screen.items() if k==model or "internal storage" in k.lower()
                      or "sdk" in k.lower() or k.startswith("Pixel ")),None)
        if not storage:
            # Android 8 exposes the emulator volume under its marketing name.
            storage=next((v for k,v in screen.items() if k in {"Internal shared storage","Android SDK built for x86_64"}),None)
        if not storage:raise RuntimeError("Internal storage missing: "+str(list(screen)))
        d.tap(storage)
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
            if "Show roots" in screen:d.shell("input","keyevent","4")
            else:time.sleep(.3)
        d.wait("存到授权目录")

    def digest(filename):
        return d.shell("sha256sum","'"+root+"/"+filename+"'").split()[0]

    open_settings("下载设置")
    # Refuse to replace a previous grant if the test device is being reused.
    reveal(d,"尚未选择导出目录")
    open_settings("设置迁移")
    d.choose("存到授权目录")
    d.wait("Show roots")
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
    d.wait("Show roots")
    cancel_picker()
    for file in ("settings.yaml",first,second,third):
        d.shell("rm","-f","'"+root+"/"+file+"'")
    d.shell("rmdir",root)
    print(d.serial,"cancel and restart preserved files; a moved tree required reauthorization; three exports matched")


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--queue", action="store_true", help="also export a completed task twice under its relative download path")
    args = parser.parse_args()
    check(Device(args.serial), args.queue)
