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
from home_rail import logical_image
from mixed_flow import expect_pixels, picture
from navigation_shell import bounds, snapshot
from slider_geometry import audit_slider


def color(index):
    return (20 + index % 210, 40 + (index * 7) % 170, 30 + (index * 19) % 195)


def seek(device, slider, fraction):
    left, top, right, bottom = slider
    device.shell("input", "tap", str(round(left + (right - left) * fraction)), str((top + bottom) // 2))


def verify_overlay(device, out, name, label, rgb, frame_size):
    keys = ("canvas", "controls", "position", "close", "play-pause", "seek", "replay")
    nodes, _ = snapshot(device, out, name, ids=["ugoira-" + key for key in keys], text=label)
    boxes = {key: bounds(nodes["ugoira-" + key]) for key in keys}
    canvas, panel, caption = (boxes[key] for key in ("canvas", "controls", "position"))
    play, slider, replay = (boxes[key] for key in ("play-pause", "seek", "replay"))
    assert canvas[1] <= boxes["close"][1] < boxes["close"][3] < panel[1], boxes
    assert panel[3] == canvas[3] and panel[1] <= caption[1] < caption[3] <= slider[1], boxes
    assert play[2] <= slider[0] < slider[2] <= replay[0], boxes
    density = int(re.findall(r"(?:Physical|Override) density:\s*(\d+)", device.shell("wm", "density"))[-1])
    for key in ("close", "play-pause", "seek", "replay"):
        left, top, right, bottom = boxes[key]
        assert canvas[0] <= left < right <= canvas[2] and canvas[1] <= top < bottom <= canvas[3], boxes
        assert min(right-left, bottom-top) + 1 >= 44 * density / 160, (key, boxes[key], density)

    image = logical_image(device, (out / (name + ".png")).read_bytes())
    cx, cy = (canvas[0]+canvas[2])//2, (canvas[1]+canvas[3])//2
    samples = {}

    def sample(key, point, expected):
        actual = image.getpixel(point)
        samples[key] = {"xy": point, "expected_rgb": expected, "actual_rgb": actual}
        assert max(abs(a-b) for a, b in zip(actual, expected)) <= 6, (key, samples, boxes)

    sample("paused frame", (cx, cy), rgb)
    scale = min((canvas[2]-canvas[0])/frame_size[0], (canvas[3]-canvas[1])/frame_size[1])
    picture_left = cx - frame_size[0]*scale/2
    picture_top = cy - frame_size[1]*scale/2
    if picture_left > canvas[0] + 8:
        sample("black letterbox", (int((picture_left+canvas[0])/2), cy), (0, 0, 0))
    elif picture_top > boxes["close"][3] + 8:
        sample("black letterbox", (cx, int((picture_top+boxes["close"][3])/2)), (0, 0, 0))
    # Tall fixtures reach the bottom of the canvas. Sample the padding above the
    # caption to measure the translucent bar without hitting its text or icons.
    padding_y = (panel[1]+caption[1])//2
    if frame_size[1] > frame_size[0]:
        assert panel[1] < padding_y < caption[1] and padding_y < cy + frame_size[1]*scale/2, boxes
        blended = tuple(round(base*.78 + channel*.22) for base, channel in zip((12,16,22), rgb))
        sample("overlay on frame", (cx, padding_y), blended)
    return {"geometry": boxes, "density_dpi": density, "pixel_samples": samples}


def check(device, visits, check_errors=False, out=None):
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
        evidence = out if out is not None else directory / "evidence"
        evidence.mkdir(parents=True, exist_ok=True)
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
            tall = directory / (stem + "-tall.zip")
            tall_size = (128, 1280)
            with ZipFile(tall, "w") as output:
                for index in (0, 200):
                    output.writestr(f"{index:03}.png", picture(tall_size, color(index)))
            files.extend([missing, pair, broken, tall])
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
            for visit in range(visits):
                device.tap(reveal(device,"选择 Ugoira 动图"))
                choose_file(metadata.name)
                choose_file(archive.name)
                expect_pixels(device, [color(i) for i in range(count)])
                time.sleep(3)
                device.shell("input","keyevent","3")
                device.shell("am","start","-W","-n",activity)
                controls = device.wait("播放", "定位到帧", "id:ugoira-seek")
                seek(device, controls["id:ugoira-seek"], .8)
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
                overlay = verify_overlay(device, evidence, f"large-{visit+1}", match[0], color(frame), (side, side))
                reader = pss()
                if visit == 0:
                    assert 0 < frame < count - 1, frame
                    track = audit_slider(device, "ugoira-seek", evidence, "slider-interior", "ugoira-position")
                    seek(device, track, .997)
                    device.wait("播放", f"第 {count} / {count} 帧 · 共 {duration} 毫秒")
                    expect_pixels(device, [color(count - 1)])
                    audit_slider(device, "ugoira-seek", evidence, "slider-maximum", "ugoira-position")
                device.shell("input","keyevent","4")
                device.wait("选择 Ugoira 动图")
                time.sleep(10)
                results.append({"frame":frame+1,"reader_pss_kib":reader,"home_10s_pss_kib":pss(), **overlay})
                print(device.serial, results[-1], flush=True)
            # One fully decoded copy of this animation is 240 MiB. The player
            # should use substantially less even alongside Android's UI allocations.
            assert max(item["reader_pss_kib"] for item in results)-home < count*side*side*4//2048
            report = {"api":device.shell("getprop","ro.build.version.sdk"),"frames":count,
                      "duration_ms":duration,"home_start_kib":home,"runs":results}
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
                open_pair(pair, tall)
                expect_pixels(device, [color(0), color(200)])
                device.shell("input", "keyevent", "3")
                device.shell("am", "start", "-W", "-n", activity)
                report["tall_frames"] = []
                for frame, fraction, index in [(1, .15, 0), (2, .85, 200)]:
                    screen = device.wait("播放", "定位到帧", "id:ugoira-seek")
                    label = f"第 {frame} / 2 帧 · 共 1120 毫秒"
                    if label not in screen:
                        seek(device, screen["id:ugoira-seek"], fraction)
                    device.wait(label)
                    expect_pixels(device, [color(index)])
                    report["tall_frames"].append(verify_overlay(device, evidence, f"tall-{frame}", label, color(index), tall_size))
                device.choose("id:ugoira-close")
                device.wait("选择 Ugoira 动图")
                assert device.shell("pidof", PACKAGE) == pid
                print(device.serial, "missing member, invalid second frame, same-process recovery and both valid pixels passed", flush=True)
            (evidence / "ugoira.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
            print(json.dumps(report))
        finally:
            device.shell("rm","-f",*remote)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--visits", type=int, default=3)
    parser.add_argument("--check-errors", action="store_true", help="also reopen valid frames after missing and unreadable members")
    parser.add_argument("--out", type=Path, help="directory for the UIAutomator trees, screenshots and measured pixels/geometry")
    args = parser.parse_args()
    if args.visits < 1:
        parser.error("--visits must be positive")
    check(Device(args.serial), args.visits, args.check_errors, args.out)
