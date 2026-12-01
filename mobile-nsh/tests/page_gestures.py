"""Verify rendered rotation, mirroring and tap navigation on a disposable test emulator."""
import argparse
import hashlib
import io
import json
import subprocess
import tempfile
import time
import uuid
import zipfile
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw
from chapter_turns import Device, open_downloads, open_more
from navigation import reveal
from home_rail import logical_image
from navigation_shell import bounds, snapshot
from slider_geometry import audit_slider
import re

COLORS = [(244, 20, 62), (25, 191, 42), (18, 63, 224), (241, 188, 9)]
SECOND_PAGE = (245, 16, 35)


def page_slider(device, out):
    from mixed_flow import expect_pixels

    # Start on the solid second page. Stage the first page twice using a real
    # track touch, cancel once and apply once. The PNGs independently distinguish
    # the committed page from the selected draft shown inside the sheet.
    for action in ("cancel", "apply"):
        device.choose("id:reader-page-picker")
        device.wait("转到第 2 页", "id:reader-page-slider")
        left, top, right, bottom = audit_slider(device, "reader-page-slider", out, "page-picker-" + action)
        device.shell("input", "tap", str(left + (right - left) // 8), str((top + bottom) // 2))
        snapshot(device, out, "page-picker-" + action + "-draft", ids=("reader-pages-apply",), text="转到第 1 页")
        device.choose("id:reader-pages-" + action)
        page = 2 if action == "cancel" else 1
        snapshot(device, out, "page-picker-" + action + "-closed", ids=("reader-canvas", "reader-page-picker"),
                 text=f"{page} / 2")
        if action == "cancel":
            expect_pixels(device, [SECOND_PAGE])
        else:
            layout(device, [0, 2, 1, 3])


def overlay_pixels(device, out):
    """Observe a fixed page at exactly the same physical location before, during and after immersion."""
    images, boxes, samples = [], [], []
    for index, name in enumerate(("reader-shown", "reader-hidden", "reader-restored")):
        if index:
            device.tap(boxes[-1])
        ids = ("reader-canvas",) if index == 1 else ("reader-canvas", "reader-more", "reader-mode", "reader-share")
        nodes, _ = snapshot(device, out, name, ids=ids)
        if index == 1:
            assert not {"reader-more", "reader-mode", "reader-share"} & nodes.keys(), "Toolbar actions remained visible"
        box = bounds(nodes["reader-canvas"])
        if boxes:
            assert box == boxes[0], f"Immersive mode moved the canvas from {boxes[0]} to {box}"
        boxes.append(box)
        mid_x, mid_y = (box[0] + box[2]) // 2, (box[1] + box[3]) // 2
        # Accessibility clips the canvas at the system navigation bar while an
        # edge-to-edge drawable may continue below it. Keep the sample centered
        # on the visible canvas and cover one third of its shorter dimension so
        # that all four quadrants are represented at every tested display density.
        radius = min(box[2] - box[0], box[3] - box[1]) // 6
        crop_box = (mid_x - radius, mid_y - radius, mid_x + radius, mid_y + radius)
        crop = logical_image(device, (out / (name + ".png")).read_bytes()).crop(crop_box)
        crop.save(out / (name + "-center.png"))
        images.append(crop)
        area = crop.width * crop.height
        histogram = crop.getcolors(area)
        fractions = [sum(count for count, rgb in histogram if max(abs(a-b) for a,b in zip(rgb, expected)) <= 8)
                     / area for expected in COLORS]
        difference = ImageChops.difference(images[0], crop)
        changed = sum(count for count, rgb in difference.getcolors(area) if rgb != (0, 0, 0))
        core_box = (radius - 48, radius - 48, radius + 48, radius + 48)
        core = crop.crop(core_box)
        core_changed = sum(n for n, rgb in difference.crop(core_box).getcolors(96 * 96) if rgb != (0, 0, 0))
        samples.append({"state": name, "canvas": box, "center_crop": crop_box, "pattern_fractions": fractions,
                        "rgb_sha256": hashlib.sha256(crop.tobytes()).hexdigest(), "changed_pixels": changed,
                        "central_96_sha256": hashlib.sha256(core.tobytes()).hexdigest(), "central_96_changed_pixels": core_changed})
        (out / "canvas.json").write_text(json.dumps({"fixture_rgb": COLORS, "samples": samples}, indent=2), encoding="utf-8")
        assert min(fractions) >= .08, f"Missing 4-color image crossing in the central crop: {samples[-1]}"
        assert changed == 0, f"{changed} of {area} center pixels changed on toolbar toggle: {samples[-1]}"
        assert core_changed == 0, f"The central 96×96 pixels shifted: {samples[-1]}"
    return boxes[0]


def layout(device, expected):
    end = time.monotonic() + 15
    while time.monotonic() < end:
        data = subprocess.check_output(["adb", "-s", device.serial, "exec-out", "screencap", "-p"], timeout=20)
        image = Image.open(io.BytesIO(data)).convert("RGB")
        image.thumbnail((180, 240), Image.Resampling.NEAREST)
        points = {color: [] for color in COLORS}
        for y in range(image.height):
            for x in range(image.width):
                color = image.getpixel((x, y))
                if color in points:
                    points[color].append((x, y))
        if min(map(len, points.values())) < 16:
            continue
        centers = [tuple(sum(coords) / len(coords) for coords in zip(*points[c])) for c in COLORS]
        rows = sorted(range(4), key=lambda i: centers[i][1])
        actual = [i for row in [rows[:2], rows[2:]] for i in sorted(row, key=lambda i: centers[i][0])]
        if actual == expected:
            return
    raise RuntimeError(f"Rendered image does not match expected quadrants {expected}")


def album_rows(device):
    rows=device.shell("content","query","--uri","content://media/external/images/media","--projection","_id:_data")
    result={}
    for line in rows.splitlines():
        match=re.search(r"_id=(\d+), _data=(.+)$",line)
        if match and "/Pictures/Pixeval/" in match[2]:
            result[match[1]]=match[2]
    return result


def check_original_scale(device):
    from itertools import groupby
    rect = device.wait("阅读画面", "id:reader-more")["阅读画面"]
    left, top, right, bottom = rect
    x, y = (left + right) // 2, (top + bottom) // 2

    def bands():
        line = device.screenshot().crop((x - 120, y, x + 120, y + 1))
        widths = [sum(1 for _ in run) for _, run in groupby(v > 128 for v in line.tobytes())]
        return widths[1:-1], line.getextrema()

    def exact():
        widths, (dark, light) = bands()
        return len(widths) >= 53 and sum(w == 4 for w in widths) >= len(widths) * .85 and dark < 32 and light > 224

    def double():
        device.shell(f"input tap {x} {y}; input tap {x} {y}")

    def wait_mode(want):
        deadline = time.monotonic() + 25
        while time.monotonic() < deadline:
            if exact() == want:
                return
            time.sleep(.25)
        raise AssertionError(f"Original scale {want} not reached: {bands()}")

    assert not exact()
    double()
    wait_mode(True)
    device.shell("input","swipe",str(x+100),str(y),str(x-100),str(y),"350")
    wait_mode(True)
    device.wait("1 / 2","id:reader-more")
    double()
    wait_mode(False)
    device.wait("id:reader-more","1 / 2")
    device.shell("input","tap",str(left+(right-left)*9//10),str(y))
    device.wait("2 / 2")
    def small_width():
        data = subprocess.check_output(["adb","-s",device.serial,"exec-out","screencap","-p"],timeout=20)
        line = Image.open(io.BytesIO(data)).convert("RGB").crop((left,y,right,y+1))
        return sum(1 for r,g,b in zip(*[iter(line.tobytes())]*3) if r>220 and g<40 and b<60)
    deadline=time.monotonic()+15
    while small_width() < (right-left)*.8:
        if time.monotonic()>deadline:raise AssertionError("Second page did not open at fit")
    double()
    deadline=time.monotonic()+20
    while abs(small_width()-180)>2:
        if time.monotonic()>deadline:raise AssertionError(f"Small original width: {small_width()} physical pixels")
    print(device.serial,"3600-pixel original rendered four physical pixels per band; pan, fit, edge page turn and 180-pixel original verified")


def check_autoplay(device):
    from mixed_flow import expect_pixels

    device.choose("id:reader-more")
    device.choose("循环播放")
    device.choose("id:playback-start")
    device.wait("2 / 2")
    expect_pixels(device, [(245, 16, 35)])
    pid = device.shell("pidof", device.package)
    device.shell("input", "keyevent", "3")
    time.sleep(6)  # Longer than the default five-second interval.
    device.shell("am", "start", "-W", "-n", device.package + "/com.longbridge.nsh.AppActivity")
    device.wait("id:reader-more", "2 / 2")
    device.choose("id:reader-more")
    device.wait("id:playback-start")
    device.shell("input", "keyevent", "4")
    time.sleep(6)
    device.wait("id:reader-more", "2 / 2")
    expect_pixels(device, [(245, 16, 35)])
    # Leave with the timer running and verify the newly opened reader stays still.
    device.choose("id:reader-more")
    device.choose("id:playback-start")
    device.wait("id:reader-more")
    device.shell("input", "keyevent", "4")
    device.choose("阅读第 1 页")
    device.wait("id:reader-more", "1 / 2")
    time.sleep(6)
    device.wait("id:reader-more", "1 / 2")
    layout(device, [0, 1, 2, 3])
    assert device.shell("pidof", device.package) == pid
    print(device.serial, "loop advanced to page 2, stopped in background and after closing the reader; same PID", pid)


def check(device, export=False, clipboard=False, album=False, zoom=False, orientation_labels=None, autoplay=False, evidence=None):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated Android emulator")
    legacy_album = album and int(device.shell("getprop","ro.build.version.sdk")) <= 28
    initial_grants = {}
    if legacy_album:
        permissions=device.shell("dumpsys","package",device.package)
        # Android 8 can automatically grant WRITE when READ in the same
        # group was already allowed. Start from the user's denied group.
        for permission in ("android.permission.WRITE_EXTERNAL_STORAGE","android.permission.READ_EXTERNAL_STORAGE"):
            initial_grants[permission] = permission+": granted=true" in permissions
            if initial_grants[permission]:
                device.shell("pm","revoke",device.package,permission)
    name = "nsh-taps-" + uuid.uuid4().hex[:8] + ".cbz"
    remote = "/sdcard/Download/" + name
    exported = name.removesuffix(".cbz") + ".png"
    with tempfile.TemporaryDirectory() as tmp:
        file = Path(tmp) / name
        image = Image.new("RGB", (180, 100))
        draw = ImageDraw.Draw(image)
        for i, color in enumerate(COLORS):
            x, y = i % 2 * 90, i // 2 * 50
            draw.rectangle((x, y, x + 89, y + 49), fill=color)
        if zoom:
            image = Image.new("RGB", (3600, 1440), "white")
            draw = ImageDraw.Draw(image)
            for x in range(0,image.width,8):
                draw.rectangle((x,0,x+3,image.height-1),fill="black")
        output = io.BytesIO()
        image.save(output, "PNG")
        with zipfile.ZipFile(file, "w") as archive:
            archive.writestr("1.png", output.getvalue())
            small = io.BytesIO()
            Image.new("RGB", (180, 100), SECOND_PAGE).save(small, "PNG")
            archive.writestr("2.png", small.getvalue())
        device.adb("push", str(file), remote)
    try:
        device.shell("am", "start", "-S", "-W", "-n", device.package + "/com.longbridge.nsh.AppActivity")
        open_downloads(device)
        device.tap(reveal(device,"选择漫画文件"))
        picker = device.wait("Show roots")
        def entry(screen):
            return next((b for label, b in screen.items() if label == name or label.startswith(name + ",")), None)
        if not entry(picker) and not any("in Downloads" in label for label in picker):
            device.choose("Show roots")
            drawer = device.wait("Downloads", "Open from")
            device.tap(drawer["Downloads"])
        end = time.monotonic() + 35
        while time.monotonic() < end:
            target = entry(device.screen())
            if target:
                device.tap(target)
                break
        device.choose("阅读第 1 页")
        if autoplay:
            check_autoplay(device)
            return
        if zoom:
            check_original_scale(device)
            return
        layout(device, [0, 1, 2, 3])
        if album or clipboard or export:
            device.choose("id:reader-share")
        if album:
            before=album_rows(device)
            seen=set(before)
            tested_denial=False
            for _ in range(2):
                device.choose("存入系统相册")
                deadline=time.monotonic()+40
                while time.monotonic()<deadline:
                    screen=device.screen()
                    allow=next((k for k in screen if k.lower()=="allow"),None)
                    deny=next((k for k in screen if k.lower()=="deny"),None)
                    if deny and allow and len(seen)==len(before):
                        device.tap(screen[deny])
                        device.choose("关闭")
                        assert album_rows(device)==before
                        tested_denial=True
                        device.choose("存入系统相册")
                        permission=device.wait(allow)
                        device.tap(permission[allow])
                    elif allow:device.tap(screen[allow])
                    elif "已保存到 Pictures/Pixeval" in screen:break
                else:raise RuntimeError("Album save did not finish: "+str(list(screen)))
                rows=album_rows(device)
                added=set(rows)-seen
                assert len(added)==1,(seen,rows)
                new_id=added.pop()
                digest=device.shell("sha256sum","'"+rows[new_id]+"'").split()[0]
                assert digest==hashlib.sha256(output.getvalue()).hexdigest(),digest
                seen.add(new_id)
            assert set(before).issubset(album_rows(device))
            if legacy_album:
                assert tested_denial,"Legacy storage permission denial was not exercised"
                print(device.serial,"denying album access created no file; explicit retry after permission grant succeeded")
            print(device.serial,"two distinct MediaStore album images match original PNG; existing entries retained")
            return
        if clipboard:
            device.choose("复制图片")
            device.wait("已请求复制图片")
            device.shell("input","keyevent","4")
            device.wait("id:reader-more")
            device.shell("input","keyevent","4")
            device.wait("阅读第 1 页")
            device.shell("input","keyevent","4")
            open_more(device)
            device.tap(reveal(device, "以图搜图"))
            device.choose("粘贴图片")
            device.wait("剪贴板图片", "发送图片并检索")
            if device.shell("id","-u")=="0":
                # On a rooted test image the granted content URI's backing
                # file can also be compared without adding any app permission.
                folder=f"/data/user/0/{device.package}/cache/nsh-clipboard/write"
                files=device.shell("ls","-1",folder).splitlines()
                assert len(files)==1,files
                digest=device.shell("sha256sum",folder+"/"+files[0]).split()[0]
                assert digest==hashlib.sha256(output.getvalue()).hexdigest(),digest
                print(device.serial,"system clipboard file matches original PNG bytes")
            device.choose("发送图片并检索")
            device.wait("请填写 SauceNAO API 密钥")
            print(device.serial,"copied original page and selected it from the system clipboard after closing the reader")
            return
        if export:
            device.choose("另存到文件")
            device.wait("SAVE")
            device.shell("input", "keyevent", "4")
            if "SAVE" in device.screen():
                # On Android 8 Back first dismisses the filename keyboard.
                device.shell("input", "keyevent", "4")
            device.wait("另存到文件")
            device.choose("另存到文件")
            screen = device.wait("SAVE", "Show roots")
            if not any("Downloads" in key for key in screen):
                device.choose("Show roots")
                device.choose("Downloads")
            screen = device.wait("SAVE")
            field = next((rect for key, rect in screen.items() if "第0001页" in key), None)
            if not field:
                raise RuntimeError(f"System file name missing: {list(screen)}")
            device.tap(field)
            device.shell("input", "keyevent", "123")
            # Move to the end, then clear the short default filename.
            device.shell("input", "keyevent", *["67"] * 20)
            device.shell("input", "text", exported)
            device.choose("SAVE")
            device.wait("已保存到所选位置")
            digest = device.shell("sha256sum", "/sdcard/Download/" + exported).split()[0]
            assert digest == hashlib.sha256(output.getvalue()).hexdigest(), digest
            print(device.serial, "system save picker cancel and exact PNG bytes in Downloads verified")
            return
        device.choose("id:reader-more")
        if orientation_labels:
            assert set(orientation_labels).issubset(device.raw_labels()), orientation_labels
        device.choose("id:reader-rotate")
        layout(device, [2, 0, 3, 1])
        device.choose("id:reader-more")
        device.choose("id:reader-mirror")
        layout(device, [0, 2, 1, 3])
        with tempfile.TemporaryDirectory() as tmp:
            out = evidence or Path(tmp)
            out.mkdir(parents=True, exist_ok=True)
            x, y, r, b = overlay_pixels(device, out)
            device.shell("input", "tap", str(x + (r-x)*9//10), str((y+b)//2))
            device.wait("2 / 2")
            page_slider(device, out)
        print(device.serial, "rotation, mirror, immersive mode, edge turn and page slider cancel/apply passed")
    finally:
        device.shell("rm", "-f", remote)
        if export:
            device.shell("rm", "-f", "/sdcard/Download/" + exported)
        for permission,was_granted in initial_grants.items():
            current=permission+": granted=true" in device.shell("dumpsys","package",device.package)
            if current!=was_granted:
                device.shell("pm","grant" if was_granted else "revoke",device.package,permission)


def settings_revocation(serial, apk):
    from export_folder import fresh_profile
    with fresh_profile(serial, apk, "io.github.pixeval.tests.history") as d:
        if d.shell("getprop", "ro.build.version.sdk") != "26":
            raise RuntimeError("The storage group is required only on legacy Android")
        for mode in ("READ", "WRITE"):
            d.shell("pm", "grant", d.package, "android.permission." + mode + "_EXTERNAL_STORAGE")
        d.shell("am", "start", "-W", "-a", "android.settings.APPLICATION_DETAILS_SETTINGS",
                "-d", "package:" + d.package)
        d.choose("Permissions")
        d.choose("Storage")
        for _ in range(10):
            if "android.permission.WRITE_EXTERNAL_STORAGE: granted=true" not in d.shell("dumpsys", "package", d.package):
                break
            screen = d.screen()
            if "Deny anyway" in screen:
                d.tap(screen["Deny anyway"])
            time.sleep(.3)
        else:
            raise AssertionError("The Android Settings screen did not revoke Storage")
        check(d, album=True)
        print(d.serial, "Android Settings revoked the previously granted storage permission")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    mode=parser.add_mutually_exclusive_group()
    mode.add_argument("--export", action="store_true")
    mode.add_argument("--clipboard",action="store_true")
    mode.add_argument("--album",action="store_true")
    mode.add_argument("--zoom",action="store_true")
    mode.add_argument("--autoplay", action="store_true")
    mode.add_argument("--settings-revoke-apk", help="test system-side revocation in an isolated Android 8 application")
    parser.add_argument("--evidence", type=Path, help="save native trees, complete screenshots and exact center-pixel diffs")
    args = parser.parse_args()
    if args.settings_revoke_apk:
        settings_revocation(args.serial, args.settings_revoke_apk)
    else:
        check(Device(args.serial), args.export,args.clipboard,args.album,args.zoom, autoplay=args.autoplay, evidence=args.evidence)
