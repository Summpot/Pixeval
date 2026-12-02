"""Seed or measure the local mixed gallery on an isolated Android userdebug emulator."""
import argparse
import io
import json
import math
import re
import subprocess
import sys
import tarfile
import tempfile
import time
import uuid
import zipfile
from pathlib import Path

from PIL import Image
from chapter_turns import Device, PACKAGE, frames, open_settings, pre_ui_reference, reveal


ROOT = f"/data/user/0/{PACKAGE}/files/nsh/{PACKAGE}"
FOLDER = ROOT + "/downloads/m0-mixed-v1"
COUNT = 1000


def color(index):
    return (42 + index * 19 % 169, 38 + index * 23 % 173, 40 + index * 29 % 169)


def picture(size, rgb, fmt="PNG"):
    data = io.BytesIO()
    Image.new("RGB", size, rgb).save(data, fmt)
    return data.getvalue()


def archive(files):
    data = io.BytesIO()
    with zipfile.ZipFile(data, "w", compression=zipfile.ZIP_DEFLATED) as out:
        for name, content in files:
            out.writestr(name, content)
    return data.getvalue()


def fixture(index):
    kind = index % 6
    stem = f"{index:04}"
    rgb = color(index)
    if kind == 0:
        contents = archive([
            ("META-INF/container.xml", '<container><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>'),
            ("book.opf", f'<package><metadata><title>M0 {stem}</title></metadata><manifest>'
             '<item id="text" href="one.xhtml" media-type="application/xhtml+xml"/>'
             '<item id="picture" href="picture.png" media-type="image/png"/>'
             '</manifest><spine><itemref idref="text"/></spine></package>'),
            ("one.xhtml", f'<html><body><h2>M0 {stem}</h2><p><ruby>星<rt>ほし</rt></ruby>'
             '<ruby style="ruby-position: under">海<rt>・</rt></ruby></p><img src="picture.png"/></body></html>'),
            ("picture.png", picture((100, 100), rgb)),
        ])
        return "Novel", "novel", "Epub", stem + ".<ext>", [(stem + ".epub", contents)]
    if kind == 1:
        images = [(f"{stem}/{n}.png", picture((144, 144), rgb if n == 0 else rgb[::-1])) for n in [1, 0]]
        return "Illustration", "ugoira", "Original", stem + ".<ext>", images + [(stem + "/intervals in milliseconds.csv", b"800,320")]
    if kind == 2:
        pages = archive((f"{n:03}.png", picture((80, 120), rgb if n == 0 else color(index + n))) for n in range(30))
        return "Illustration", "manga", "Cbz", stem + ".<ext>", [(stem + ".cbz", pages)]
    ext, fmt, height = [("png", "PNG", 2048), ("jpg", "JPEG", 72), ("webp", "WEBP", 180)][kind - 3]
    name = f"{stem}.{ext}"
    return "Illustration", "illust", "Original", name, [(name, picture((128, height), rgb, fmt))]


def raw_animation_fixture(index):
    frames = [("z.png", (200, 60, 90), 640), ("a.png", (40, 170, 150), 360)]
    timing = json.dumps({"frames": [{"file": name, "delay": ms} for name, _, ms in frames]}).encode()
    zipped = archive([(name, picture((144, 144), rgb)) for name, rgb, _ in reversed(frames)])
    stem = str(index)
    return "Illustration", "ugoira", "OriginalZip", stem + ".<ext>", [
        (stem + ".zip", zipped), (stem + ".zip.ugoira.json", timing)]


def seed(device, raw_zip=False):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Fixture seeding requires an isolated emulator")
    if device.shell("id", "-u") != "0":
        raise RuntimeError("Use adb root on the disposable userdebug emulator before seeding")
    uid = device.shell("stat", "-c", "%u", ROOT)
    if not uid.isdigit():
        raise RuntimeError("Open the app once to initialize its local profile")

    def as_app(args, data):
        return subprocess.run(["adb", "-s", device.serial, "shell", "-T", "su", uid, *args],
                              input=data, stdout=subprocess.PIPE, check=True, timeout=160).stdout

    def sql(query):
        return as_app(["sqlite3", "-bail", ROOT + "/profile/pixeval.db"], query.encode()).decode().strip()

    folder = ROOT + "/downloads/raw-ugoira-v1" if raw_zip else FOLDER
    indices = [9999] if raw_zip else range(COUNT)
    marker_value = "raw-ugoira-v1" if raw_zip else "mixed-v1"
    count_query = f"SELECT count(*) FROM DownloadHistoryEntry WHERE Destination LIKE '{folder}/%';"
    count = int(sql(count_query))
    existing = device.shell("sh", "-c", f"'if test -e {folder}; then echo yes; fi'") == "yes"
    marker = folder + "/.pixeval-m0-fixture"
    owned = existing and device.shell("sh", "-c", f"'if test -f {marker}; then cat {marker}; fi'") == marker_value
    if owned and count == len(indices):
        device.shell("restorecon", "-RF", folder)
        return {"existing_fixtures": count}
    if count or (existing and not owned):
        raise RuntimeError("The reserved fixture folder or its records already exist")
    device.shell("am", "force-stop", PACKAGE)
    as_app(["mkdir", "-p", folder], b"")
    as_app(["chmod", "0700", folder], b"")
    as_app(["tee", marker], (marker_value + "\n").encode())
    tar = io.BytesIO()
    commands = ["BEGIN IMMEDIATE;"]
    with tarfile.open(fileobj=tar, mode="w") as out:
        for index in indices:
            model, kind, fmt, destination, files = raw_animation_fixture(index) if raw_zip else fixture(index)
            if kind == "ugoira" and fmt == "Original":
                directory = tarfile.TarInfo(f"{index:04}/")
                directory.type, directory.mode = tarfile.DIRTYPE, 0o700
                directory.uid = directory.gid = int(uid)
                out.addfile(directory)
            for name, data in files:
                info = tarfile.TarInfo(name)
                info.size, info.mode, info.mtime = len(data), 0o600, 1770000000 + index
                info.uid = info.gid = int(uid)
                out.addfile(info, io.BytesIO(data))
            payload = json.dumps(dict(id=8400000 + index, title=f"M0 {index:04}", type=kind,
                user=dict(id=9, name="Fixture", account="fixture"), image_urls={},
                create_date="2024-01-01T00:00:00Z", page_count=30 if kind == "manga" else 1))
            commands.append(f"INSERT INTO ArtworkPayloadEntry(SerializedArtwork) VALUES('{payload}');")
            commands.append("INSERT INTO DownloadHistoryEntry(ArtworkPayloadEntryId,SerializeKey,Destination,State,FormatToken)"
                            f" VALUES(last_insert_rowid(),'Mako.Model.{model}','{folder}/{destination}',7,'{fmt}');")
    remote = "/data/local/tmp/pixeval-mixed-" + uuid.uuid4().hex + ".tar"
    with tempfile.TemporaryDirectory() as directory:
        local = Path(directory) / "fixtures.tar"
        local.write_bytes(tar.getvalue())
        try:
            device.adb("push", str(local), remote)
            device.shell("chmod", "0644", remote)
            as_app(["tar", "-xf", remote, "-C", folder], b"")
        finally:
            device.shell("rm", "-f", remote)
    # Older userdebug images omit the app's SELinux categories when su runs tar.
    device.shell("restorecon", "-RF", folder)
    sql("\n".join(commands + ["COMMIT;"]))
    if int(sql(count_query)) != len(indices):
        raise RuntimeError("The fixture transaction did not complete")
    return {"seeded_fixtures": len(indices)}


def check_raw_animation(device):
    device.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
    device.tap(reveal(device, "id:home-local-feed"))
    device.choose("阅读《M0 9999》")
    expect_pixels(device, [(200, 60, 90), (40, 170, 150)])
    # uiautomator waits for an idle window. Backgrounding the app pauses
    # the continuously changing frame counter through the normal lifecycle.
    device.shell("input", "keyevent", "3")
    device.shell("am", "start", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
    device.wait("播放")
    for n, rgb in [(1, (200, 60, 90)), (2, (40, 170, 150))]:
        screen = device.wait("id:ugoira-seek", "定位到帧")
        label = f"第 {n} / 2 帧 · 共 1000 毫秒"
        if label not in screen:
            left, top, right, bottom = screen["id:ugoira-seek"]
            x = left + (right - left) * (1 if n == 1 else 3) // 4
            device.shell("input", "tap", str(x), str((top + bottom) // 2))
        device.wait(label)
        expect_pixels(device, [rgb])
    device.shell("input", "keyevent", "4")
    device.wait("阅读《M0 9999》")
    return {"sdk": device.shell("getprop", "ro.build.version.sdk"), "frames_verified": 2, "duration_ms": 1000}


def screen_image(device):
    data = subprocess.check_output(["adb", "-s", device.serial, "exec-out", "screencap", "-p"], timeout=30)
    return Image.open(io.BytesIO(data)).convert("RGB")


def expect_pixels(device, colors):
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        image = screen_image(device)
        area = image.crop((0, int(image.height * .1), image.width, int(image.height * .82)))
        area.thumbnail((120, 160))
        palette = area.getcolors(area.width * area.height)
        if any(count >= 20 and max(abs(a - b) for a, b in zip(candidate, rgb)) <= 8
               for count, candidate in palette for rgb in colors):
            return
    raise RuntimeError(f"Expected fixture color(s) {colors} in the reader")


def measure(device, cold, rounds, restart=True, repeat_ugoira=False):
    if restart:
        device.shell("am", "start", "-S", "-W", "-f", "0x10008000", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
    historical = pre_ui_reference(device)
    home = ("本地作品流",) if historical else ("账号 · 本地访客", "更多")
    device.wait(*home)
    pid = device.shell("pidof", PACKAGE)
    if not pid.isdecimal():
        raise RuntimeError("Expected one Pixeval process")
    if cold:
        if device.shell("getprop", "ro.kernel.qemu") != "1":
            raise RuntimeError("Use a disposable emulator for the cache-clearing run")
        if historical:
            device.tap(reveal(device, "图片缓存"))
        else:
            open_settings(device)
            device.tap(reveal(device, "id:hub-Cache"))
        device.tap(reveal(device, "清理图片缓存"))
        confirm = device.wait("清理图片缓存？")
        resources = json.loads((Path(__file__).resolve().parents[1] / "locales/data.json").read_text(encoding="utf-8"))
        buttons = {value.casefold() for value in resources["data.Purge"].values()}
        button = next(bounds for label, bounds in confirm.items() if label.casefold() in buttons)
        device.tap(button)
        reveal(device, "已清理图片缓存")
        # The old home retains the scroll position of its cache shortcut.
        # Its feed can be offscreen until the measured navigation below.
        destinations = ("选择小说文件",) if historical else ("id:settings-center", "id:more-page", "id:home-guest")
        for destination in destinations:
            device.shell("input", "keyevent", "4")
            device.wait(destination)
        if not historical:
            device.wait(*home)
    def memory_usage():
        output = device.shell("dumpsys", "meminfo", PACKAGE)
        match = re.search(r"TOTAL PSS:\s+(\d+)", output) or re.search(r"^\s*TOTAL\s+(\d+)", output, re.MULTILINE)
        usage = {"total": int(match[1])}
        for label in ("Java Heap", "Native Heap", "Code", "Stack", "Graphics", "Private Other", "System"):
            field = re.search(rf"^\s*{label}:\s+(\d+)", output, re.MULTILINE)
            if field:
                usage[label] = int(field[1])
        usage["objects"] = {
            label: int(count) for label, count in re.findall(
                r"\b(Views|ViewRootImpl|Activities|AppContexts|WebViews):\s*(\d+)", output)
        }
        return usage

    baseline = memory_usage()
    device.shell("dumpsys", "gfxinfo", PACKAGE, "reset")
    timings = {}
    def collect():
        timings.update(frames(device.shell("dumpsys", "gfxinfo", PACKAGE, "framestats")))
    initial = dict(frames(device.shell("dumpsys", "gfxinfo", PACKAGE, "framestats")))
    device.tap(reveal(device, "本地作品流" if historical else "id:home-local-feed"))
    device.wait("刷新")
    deadline = time.monotonic() + 60
    while time.monotonic() < deadline:
        screen = device.screen()
        if any(re.search(r"M0 \d{4}", label) for label in screen):
            break
    else:
        raise RuntimeError(f"Fixture gallery did not load: {list(screen)[:30]}")
    width, height = device.input_size()
    memory, drifts, visited = [], [], []
    for cycle in range(rounds):
        # Five positions in descending order advances by one fixture type.
        # Drive towards the same work even when device fling distances differ.
        index = COUNT - 9 if repeat_ugoira else COUNT - 4 - cycle * 5
        kind = index % 6
        label = f"阅读《M0 {index:04}》"
        if cycle and not repeat_ugoira:
            device.shell("input", "swipe", str(width // 2), str(int(height * .72)),
                         str(width // 2), str(int(height * .42)), "145")
        for _ in range(35):
            screen = device.screen()
            box = screen.get(label)
            if box and box[3] - box[1] > 50:
                break
            visible = [int(m[1]) for card in screen if (m := re.fullmatch(r"阅读《M0 (\d{4})》", card))]
            if not visible:
                continue
            down = index < (max(visible) + min(visible)) / 2
            first, last = (.70, .40) if down else (.40, .70)
            device.shell("input", "swipe", str(width // 2), str(int(height * first)),
                         str(width // 2), str(int(height * last)), "300")
        else:
            raise RuntimeError(f"Could not locate {label}: {list(screen)[:40]}")
        print(f"Round {cycle + 1}/{rounds}, fixture {index}, type {kind}", file=sys.stderr, flush=True)
        collect()
        device.tap(box)
        if kind == 0:
            device.wait("打开小说目录")
        elif kind == 2:
            device.choose("阅读第 1 页")
            device.wait("下一页")
        elif kind >= 3:
            device.wait("适宽" if historical else "id:reader-mode")
            if kind == 3:
                if not historical:
                    device.choose("id:reader-mode")
                device.choose("适宽")
                device.wait("整图" if historical else "id:artwork-long-reader")
        expected = color(index)
        if repeat_ugoira:
            expect_pixels(device, [expected])
            expect_pixels(device, [expected[::-1]])
        else:
            expect_pixels(device, [expected, expected[::-1]] if kind == 1 else [expected])
        memory.append(memory_usage()["total"])
        collect()
        device.shell("input", "keyevent", "4")
        if kind == 2:
            device.wait("阅读第 1 页")
            device.shell("input", "keyevent", "4")
        after = (device.wait(label) if historical else device.wait("id:artwork-flow", label))[label]
        drift = max(abs(a - b) for a, b in zip(box, after))
        if drift > 4:
            raise RuntimeError(f"Anchor moved for {index}: {box} -> {after}")
        drifts.append(drift)
        visited.append(index)
        collect()
    device.shell("input", "keyevent", "4")
    device.wait(*home)
    time.sleep(2)
    home = memory_usage()
    time.sleep(8)
    settled = memory_usage()
    valid = [record for key, record in timings.items() if key not in initial]
    times = sorted(value for value, _ in valid)
    deadlines = [late for _, late in valid if late is not None]
    if device.shell("pidof", PACKAGE) != pid:
        raise RuntimeError("The Pixeval process changed during the pass")
    return {"pid": pid, "sdk": device.shell("getprop", "ro.build.version.sdk"), "abi": device.shell("getprop", "ro.product.cpu.abi"),
            "cache": "cold" if cold else "preserved", "rounds": rounds, "visited": visited, "frames": len(times),
            "p95_ms": round(times[math.ceil(len(times) * .95) - 1], 2), "missed_deadlines": sum(deadlines) if deadlines else None,
            "over_60hz_frame_budget": sum(duration > 1000 / 60 for duration in times),
            "max_anchor_drift_px": max(drifts), "incorrect_images": 0, "initial_pss_kib": baseline["total"],
            "sampled_reader_pss_kib": memory, "returned_home_2s_pss_kib": home["total"],
            "returned_home_10s_pss_kib": settled["total"],
            "home_objects": {"before": baseline.pop("objects"), "after": settled.pop("objects")},
            "home_memory_kib": {"before": baseline, "after": settled}}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("action", choices=["seed", "cold", "warm", "seed-raw-zip", "check-raw-zip"])
    parser.add_argument("--rounds", type=int, default=20)
    parser.add_argument("--passes", type=int, default=1, help="repeat the same workload without restarting the process")
    parser.add_argument("--continue-pid", help="continue warm passes from the home screen of this existing process")
    parser.add_argument("--repeat-ugoira", action="store_true", help="reopen the same two-frame animation and check both frames on every visit")
    args = parser.parse_args()
    if not 1 <= args.rounds <= (COUNT - 4) // 5 + 1:
        parser.error("--rounds exceeds the fixture range")
    if args.passes < 1:
        parser.error("--passes must be positive")
    device = Device(args.serial)
    if args.continue_pid and (args.action != "warm" or not args.continue_pid.isdecimal()):
        parser.error("--continue-pid requires a warm run and a numeric process ID")
    if args.action in ["seed", "seed-raw-zip"]:
        print(json.dumps(seed(device, args.action == "seed-raw-zip"), ensure_ascii=False))
    elif args.action == "check-raw-zip":
        print(json.dumps(check_raw_animation(device), ensure_ascii=False))
    else:
        expected_pid = args.continue_pid
        for turn in range(args.passes):
            if expected_pid and device.shell("pidof", PACKAGE) != expected_pid:
                raise RuntimeError("The selected process is no longer running")
            result = measure(device, args.action == "cold" and turn == 0, args.rounds,
                             restart=turn == 0 and not args.continue_pid, repeat_ugoira=args.repeat_ugoira)
            if expected_pid and result["pid"] != expected_pid:
                raise RuntimeError("The process changed during the measurement")
            expected_pid = result["pid"]
            print(json.dumps(dict(result, process_pass=turn + 1), ensure_ascii=False), flush=True)
