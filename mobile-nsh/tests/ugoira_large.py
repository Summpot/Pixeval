"""Exercise bounded playback, seeking, and teardown on a 240-frame Ugoira."""
import argparse
import json
import re
import tempfile
import time
import uuid
from pathlib import Path
from zipfile import ZipFile

from chapter_turns import Device, PACKAGE, downloads, reveal, open_downloads
from mixed_flow import expect_pixels, picture


def color(index):
    return (20 + index % 210, 40 + (index * 7) % 170, 30 + (index * 19) % 195)


def check(device, visits, check_errors=False):
    assert device.serial.startswith("emulator-") and device.shell("getprop", "ro.kernel.qemu") == "1"
    count, side = 240, 512
    stem = "Pixeval-Large-" + uuid.uuid4().hex[:10]
    timing = [{"file": f"{i:03}.png", "delay": [90, 130, 180][i % 3]} for i in range(count)]
    duration = sum(f["delay"] for f in timing)
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"

    def pss():
        stats = device.shell("dumpsys", "meminfo", PACKAGE)
        total = re.search(r"TOTAL PSS:\s+(\d+)", stats) or re.search(r"^\s*TOTAL\s+(\d+)", stats, re.M)
        return int(total[1])

    def choose_file(name):
        downloads(device)
        device.tap(reveal(device, name))

    with tempfile.TemporaryDirectory() as temp:
        directory = Path(temp)
        metadata, archive = directory/(stem+".json"), directory/(stem+".zip")
        metadata.write_text(json.dumps({"frames": timing}), encoding="utf-8")
        with ZipFile(archive, "w") as output:
            for i in reversed(range(count)):
                output.writestr(timing[i]["file"], picture((side, side), color(i)))
        files = [metadata, archive]
        if check_errors:
            missing = directory / (stem + "-missing.json")
            missing.write_text(json.dumps({"frames": [{"file": "absent.png", "delay": 100}]}), encoding="utf-8")
            pair = directory / (stem + "-pair.json")
            pair.write_text(json.dumps({"frames": [{"file": "000.png", "delay": 800},
                                                    {"file": "200.png", "delay": 320}]}), encoding="utf-8")
            broken = directory / (stem + "-broken.zip")
            with ZipFile(broken, "w") as output:
                output.writestr("000.png", picture((side, side), color(0)))
                output.writestr("200.png", b"not an image")
            files.extend([missing, pair, broken])
        remote = ["/sdcard/Download/"+p.name for p in files]
        assert all(device.shell("sh", "-c", f"'if test -e {path}; then echo present; fi'") != "present" for path in remote)
        try:
            for path, target in zip(files, remote):
                device.adb("push", str(path), target)
            device.shell("am","start","-S","-W","-n",activity)
            open_downloads(device)
            reveal(device, "选择 Ugoira 动图")
            home = pss()
            results = []
            for _ in range(visits):
                device.tap(reveal(device,"选择 Ugoira 动图"))
                choose_file(metadata.name)
                choose_file(archive.name)
                expect_pixels(device, [color(i) for i in range(count)])
                time.sleep(3)
                device.shell("input","keyevent","3")
                device.shell("am","start","-W","-n",activity)
                controls = device.wait("播放","定位到帧")
                _, top, _, bottom = controls["定位到帧"]
                width = device.screenshot().width
                device.shell("input","tap",str(width*4//5),str((top+bottom)//2))
                end = time.monotonic()+20
                while time.monotonic() < end:
                    labels=device.screen()
                    match=next((m for label in labels if (m:=re.fullmatch(fr"第 (\d+) / {count} 帧 · 共 {duration} 毫秒",label))),None)
                    if match and int(match[1]) > count//2:
                        break
                else:
                    raise AssertionError("Seeking did not reach the second half of the animation")
                frame=int(match[1])-1
                expect_pixels(device,[color(frame)])
                reader = pss()
                device.shell("input","keyevent","4")
                device.wait("选择 Ugoira 动图")
                time.sleep(10)
                results.append({"frame":frame+1,"reader_pss_kib":reader,"home_10s_pss_kib":pss()})
                print(device.serial, results[-1], flush=True)
            # One fully decoded copy of this animation is 240 MiB. The player
            # should use substantially less even alongside Android's UI allocations.
            assert max(item["reader_pss_kib"] for item in results)-home < count*side*side*4//2048
            print(json.dumps({"api":device.shell("getprop","ro.build.version.sdk"),"frames":count,
                              "duration_ms":duration,"home_start_kib":home,"runs":results}))
            if check_errors:
                pid = device.shell("pidof", PACKAGE)
                def open_pair(manifest, images):
                    device.tap(reveal(device, "选择 Ugoira 动图"))
                    choose_file(manifest.name)
                    choose_file(images.name)

                open_pair(missing, archive)
                reveal(device, "动图缺少帧：absent.png")
                open_pair(pair, broken)
                end = time.monotonic() + 20
                while time.monotonic() < end:
                    if any(label.startswith("第 2 帧：") for label in device.screen()):
                        break
                else:
                    raise AssertionError("The player did not identify the invalid second frame")
                device.shell("input", "keyevent", "4")
                open_pair(pair, archive)
                expect_pixels(device, [color(0), color(200)])
                device.shell("input", "keyevent", "3")
                device.shell("am", "start", "-W", "-n", activity)
                width = device.screenshot().width
                for frame, x, index in [(1, width // 4, 0), (2, width * 3 // 4, 200)]:
                    screen = device.wait("播放", "定位到帧")
                    label = f"第 {frame} / 2 帧 · 共 1120 毫秒"
                    if label not in screen:
                        _, y1, _, y2 = screen["定位到帧"]
                        device.shell("input", "tap", str(x), str((y1 + y2) // 2))
                    device.wait(label)
                    expect_pixels(device, [color(index)])
                device.shell("input", "keyevent", "4")
                device.wait("选择 Ugoira 动图")
                assert device.shell("pidof", PACKAGE) == pid
                print(device.serial, "missing member, invalid second frame, same-process recovery and both valid pixels passed", flush=True)
        finally:
            device.shell("rm","-f",*remote)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--visits", type=int, default=3)
    parser.add_argument("--check-errors", action="store_true", help="also reopen valid frames after missing and unreadable members")
    args = parser.parse_args()
    if args.visits < 1:
        parser.error("--visits must be positive")
    check(Device(args.serial), args.visits, args.check_errors)
