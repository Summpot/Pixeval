"""Encode with the installed Android host, then inspect and decode its MP4 with FFmpeg."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import uuid
from PIL import Image
from chapter_turns import Device, PACKAGE


def check(d, sample=None):
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an isolated emulator")
    app = next(line.removeprefix("package:") for line in d.shell("pm", "path", PACKAGE).splitlines() if line.endswith("base.apk"))
    root = "/data/local/tmp/pixeval-mp4-" + uuid.uuid4().hex
    sdk = Path(os.environ.get("ANDROID_HOME") or os.environ["ANDROID_SDK_ROOT"])
    build = max((p for p in (sdk/"build-tools").iterdir() if p.name.replace(".", "").isdigit()),
                key=lambda p: tuple(map(int, p.name.split("."))))
    jar = max((p for p in (sdk/"platforms").glob("android-*") if p.name[8:].isdigit()),
              key=lambda p: int(p.name[8:])) / "android.jar"
    source = Path(__file__).resolve().parent
    colors = [(229,14,23), (15,218,37), (22,31,228)]
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        subprocess.run(["javac", "--release", "8", "-cp", str(jar), "-d", str(tmp),
                        str(source/"fixtures/Mp4Probe.java"), str(source.parent/"android/src/PixevalMp4.java"),
                        str(source.parent/"android/src/PixevalMp4Timing.java")], check=True)
        # Only the entry point goes in the probe dex. The production class must come from the APK.
        dex = tmp/"probe.jar"
        subprocess.run([shutil.which("d8",path=str(build)), "--min-api", "26", "--lib", str(jar),
                        "--classpath", str(tmp), "--output", str(dex), str(tmp/"Mp4Probe.class")], check=True)
        d.shell("mkdir", root)
        owned = ["probe.jar", "z.png", "a.png", "m.png", "sample.mp4", "single.mp4", "equal.mp4", "invalid.mp4"]
        try:
            d.adb("push", str(dex), root+"/probe.jar")
            d.shell("chmod", "444", root+"/probe.jar")
            for name, color in zip(owned[1:4], colors):
                frame = tmp/name
                Image.new("RGB", (160,120), color).save(frame)
                d.adb("push", str(frame), root+"/"+name)
            output = d.shell("env", f"CLASSPATH={app}:{root}/probe.jar", "app_process", "/system/bin", "Mp4Probe", root)
            if "AssertionError" in output: raise RuntimeError(output)
            path = tmp/"sample.mp4"
            d.adb("pull", root+"/sample.mp4", str(path))
            if sample:
                with open(sample, "xb") as saved:
                    saved.write(path.read_bytes())
            probe = json.loads(subprocess.check_output(["ffprobe","-v","error","-select_streams","v:0","-show_streams",
                "-show_packets","-show_entries","packet=pts_time,duration_time:stream=codec_name,width,height,duration",
                "-of","json",str(path)]))
            stream, = probe["streams"]
            assert (stream["codec_name"],stream["width"],stream["height"]) == ("h264",160,120)
            assert abs(float(stream["duration"]) - .490) < .002, stream
            packets = probe["packets"]
            assert len(packets) == 3
            for packet, start, delay in zip(packets,(0,.080,.220),(.080,.140,.270)):
                assert abs(float(packet["pts_time"]) - start) < .002, packet
                assert abs(float(packet["duration_time"]) - delay) < .002, packet
            pixels = subprocess.check_output(["ffmpeg","-v","error","-i",str(path),"-fps_mode","passthrough",
                "-vf","scale=1:1","-pix_fmt","rgb24","-f","rawvideo","pipe:1"])
            assert len(pixels) == 9
            for index, expected in enumerate(colors):
                actual = pixels[3*index:3*index+3]
                assert max(abs(a-b) for a,b in zip(actual,expected)) < 16, (list(actual),expected)
            print(d.serial, "decoded all three frames in metadata order, 80/140/270 ms, 490 ms total")
            for name, expected in [("single.mp4", [.370]), ("equal.mp4", [.090] * 3)]:
                other = tmp/name
                d.adb("pull", root+"/"+name, str(other))
                durations = subprocess.check_output(["ffprobe","-v","error","-select_streams","v:0",
                    "-show_entries","packet=duration_time","-of","csv=p=0",str(other)], text=True).splitlines()
                assert len(durations) == len(expected), durations
                assert all(abs(float(value)-delay) < .002 for value,delay in zip(durations,expected)), durations
            print(d.serial, "single frame 370 ms and three equal frames 90 ms each; incomplete input rejected")
        finally:
            d.shell("rm", "-f", *[root+"/"+name for name in owned])
            # Android 8 compiles the probe dex beside the test jar.
            if "oat" in d.shell("ls", root).splitlines():
                arch = d.shell("getprop", "ro.product.cpu.abi")
                if arch not in ("x86_64", "arm64-v8a"): raise RuntimeError("Unknown test emulator ABI")
                oat = root + "/oat/" + ("arm64" if arch == "arm64-v8a" else arch)
                d.shell("rm", "-f", oat+"/probe.odex", oat+"/probe.vdex")
                d.shell("rmdir", oat, root+"/oat")
            d.shell("rmdir", root)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--sample", help="keep the generated MP4 at a new path")
    args = parser.parse_args()
    check(Device(args.serial), args.sample)
