"""Seed or measure the local mixed gallery on an isolated Android userdebug emulator."""
import argparse
import io
import json
import math
import re
import subprocess
import tarfile
import tempfile
import time
import uuid
import zipfile
from pathlib import Path

from PIL import Image
from chapter_turns import Device, PACKAGE, frames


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


def seed(device):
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

    count_query = f"SELECT count(*) FROM DownloadHistoryEntry WHERE Destination LIKE '{FOLDER}/%';"
    count = int(sql(count_query))
    existing = device.shell("sh", "-c", f"'if test -e {FOLDER}; then echo yes; fi'") == "yes"
    marker = FOLDER + "/.pixeval-m0-fixture"
    owned = existing and device.shell("sh", "-c", f"'if test -f {marker}; then cat {marker}; fi'") == "mixed-v1"
    if owned and count == COUNT:
        return {"existing_fixtures": count}
    if count or (existing and not owned):
        raise RuntimeError("The reserved fixture folder or its records already exist")
    device.shell("am", "force-stop", PACKAGE)
    as_app(["mkdir", "-p", FOLDER], b"")
    as_app(["tee", marker], b"mixed-v1\n")
    tar = io.BytesIO()
    commands = ["BEGIN IMMEDIATE;"]
    with tarfile.open(fileobj=tar, mode="w") as out:
        for index in range(COUNT):
            model, kind, fmt, destination, files = fixture(index)
            if kind == "ugoira":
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
                            f" VALUES(last_insert_rowid(),'Mako.Model.{model}','{FOLDER}/{destination}',7,'{fmt}');")
    remote = "/data/local/tmp/pixeval-mixed-" + uuid.uuid4().hex + ".tar"
    with tempfile.TemporaryDirectory() as directory:
        local = Path(directory) / "fixtures.tar"
        local.write_bytes(tar.getvalue())
        try:
            device.adb("push", str(local), remote)
            device.shell("chmod", "0644", remote)
            as_app(["tar", "-xf", remote, "-C", FOLDER], b"")
        finally:
            device.shell("rm", "-f", remote)
    sql("\n".join(commands + ["COMMIT;"]))
    if int(sql(count_query)) != COUNT:
        raise RuntimeError("The fixture transaction did not complete")
    return {"seeded_fixtures": COUNT}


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


def measure(device, cold, rounds):
    device.shell("am", "start", "-S", "-W", "-f", "0x10008000", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
    def home_button(label, towards_bottom):
        image = screen_image(device)
        x, height = str(image.width // 2), image.height
        first, last = (.77, .32) if towards_bottom else (.32, .77)
        for _ in range(5):
            screen = device.screen()
            if label in screen:
                device.tap(screen[label])
                return
            device.shell("input", "swipe", x, str(int(height * first)), x, str(int(height * last)), "280")
        device.choose(label)

    device.wait("本地作品流")
    if cold:
        if device.shell("getprop", "ro.kernel.qemu") != "1":
            raise RuntimeError("Use a disposable emulator for the cache-clearing run")
        home_button("图片缓存", True)
        device.choose("清理图片缓存")
        device.choose("清理")
        device.wait("已清理图片缓存")
        device.shell("input", "keyevent", "4")
    def pss():
        output = device.shell("dumpsys", "meminfo", PACKAGE)
        match = re.search(r"TOTAL PSS:\s+(\d+)", output) or re.search(r"^\s*TOTAL\s+(\d+)", output, re.MULTILINE)
        return int(match[1])

    baseline = pss()
    device.shell("dumpsys", "gfxinfo", PACKAGE, "reset")
    timings = {}
    def collect():
        timings.update(frames(device.shell("dumpsys", "gfxinfo", PACKAGE, "framestats")))
    initial = dict(frames(device.shell("dumpsys", "gfxinfo", PACKAGE, "framestats")))
    home_button("本地作品流", False)
    screen = device.wait("刷新")
    image = screen_image(device)
    width, height = image.size
    memory, drifts, visited = [], [], []
    for cycle in range(rounds):
        kind = cycle % 6
        for attempt in range(24):
            if attempt or cycle:
                device.shell("input", "swipe", str(width // 2), str(int(height * .78)),
                             str(width // 2), str(int(height * .35)), "155")
                time.sleep(.5)
            screen = device.screen()
            cards = [(int(match[1]), label, box) for label, box in screen.items()
                     if (match := re.fullmatch(r"阅读《M0 (\d{4})》", label))
                     and int(match[1]) % 6 == kind and box[3] - box[1] > 50]
            if cards:
                break
        else:
            raise RuntimeError(f"No fixture of type {kind} was visible")
        index, label, box = min(cards, key=lambda card: abs((card[2][1] + card[2][3]) / 2 - height / 2))
        collect()
        device.tap(box)
        if kind == 0:
            device.wait("打开小说目录")
        elif kind == 1:
            device.wait("从头播放")
        elif kind == 2:
            device.choose("阅读第 1 页")
            device.wait("下一页")
        else:
            device.wait("适宽")
            if kind == 3:
                device.choose("适宽")
                device.wait("整图")
        expected = color(index)
        expect_pixels(device, [expected, expected[::-1]] if kind == 1 else [expected])
        memory.append(pss())
        collect()
        device.shell("input", "keyevent", "4")
        if kind == 2:
            device.wait("阅读第 1 页")
            device.shell("input", "keyevent", "4")
        after = device.wait(label)[label]
        drift = max(abs(a - b) for a, b in zip(box, after))
        if drift > 4:
            raise RuntimeError(f"Anchor moved for {index}: {box} -> {after}")
        drifts.append(drift)
        visited.append(index)
        collect()
    device.shell("input", "keyevent", "4")
    device.wait("本地作品流")
    time.sleep(2)
    valid = [record for key, record in timings.items() if key not in initial]
    times = sorted(value for value, _ in valid)
    deadlines = [late for _, late in valid if late is not None]
    return {"sdk": device.shell("getprop", "ro.build.version.sdk"), "abi": device.shell("getprop", "ro.product.cpu.abi"),
            "cache": "cold" if cold else "preserved", "rounds": rounds, "visited": visited, "frames": len(times),
            "p95_ms": round(times[math.ceil(len(times) * .95) - 1], 2), "missed_deadlines": sum(deadlines) if deadlines else None,
            "max_anchor_drift_px": max(drifts), "incorrect_images": 0, "initial_pss_kib": baseline,
            "sampled_reader_pss_kib": memory, "returned_home_pss_kib": pss()}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("action", choices=["seed", "cold", "warm"])
    parser.add_argument("--rounds", type=int, default=20)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    device = Device(args.serial)
    result = seed(device) if args.action == "seed" else measure(device, args.action == "cold", args.rounds)
    print(json.dumps(result, ensure_ascii=False))
