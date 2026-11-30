"""Run the mobile Rust queue against local frame data, then open its files with Pillow.

Build the mobile_ugoira_outputs test for the host or the emulator's Rust target
with cargo test --release -p pixeval_native --test mobile_ugoira_outputs --no-run.
Pass the resulting test executable and, for an Android build, --serial emulator-....
"""
import argparse
import io
import json
import os
import re
import subprocess
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from zipfile import ZipFile

from PIL import Image

COLORS = [(231, 14, 23), (12, 212, 47), (18, 34, 219)]
DELAYS = [80, 140, 270]
NAMES = ["z.png", "a.png", "m.png"]


def assets():
    files = {}
    archive = io.BytesIO()
    with ZipFile(archive, "w") as zipped:
        for index in [1, 2, 0]:
            png = io.BytesIO()
            Image.new("RGB", (24, 32), COLORS[index]).save(png, format="PNG")
            files[f"/ugoira{index}.png"] = png.getvalue()
            zipped.writestr(NAMES[index], png.getvalue())
    files["/original.zip"] = archive.getvalue()
    return files


def verify(folder, files):
    for name, fmt in [("动画11.gif", "GIF"), ("动画12.png", "PNG"), ("动画13.webp", "WEBP")]:
        with Image.open(folder/name) as art:
            assert art.format == fmt and art.size == (24, 32) and art.n_frames == 3
            for index, expected in enumerate(COLORS):
                art.seek(index)
                assert art.convert("RGB").getpixel((12, 16)) == expected
                assert art.info["duration"] == DELAYS[index], (fmt, index, art.info)
    archive = folder/"动画14.zip"
    assert archive.read_bytes() == files["/original.zip"]
    frames = json.loads(archive.with_suffix(".zip.ugoira.json").read_bytes())["frames"]
    assert [(frame["file"], frame["delay"]) for frame in frames] == list(zip(NAMES, DELAYS))
    with ZipFile(archive) as zipped:
        for frame, color in zip(frames, COLORS):
            with Image.open(io.BytesIO(zipped.read(frame["file"]))) as art:
                assert art.convert("RGB").getpixel((12, 16)) == color


def run(binary, serial):
    files = assets()
    class Origin(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path not in files:
                self.send_error(404)
                return
            data = files[self.path]
            self.send_response(200)
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
        def log_message(self, *args):
            pass

    with tempfile.TemporaryDirectory() as tmp, ThreadingHTTPServer(("127.0.0.1", 0), Origin) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        flags = ["--ignored", "--exact", "produce_ugoira_outputs", "--nocapture"]
        folder = Path(tmp)
        try:
            if serial:
                adb = ["adb", "-s", serial]
                def shell(*args):
                    return subprocess.check_output([*adb, "shell", *args], text=True).strip()
                assert serial.startswith("emulator-") and shell("getprop", "ro.kernel.qemu") == "1"
                root = shell("mktemp", "-d", "/data/local/tmp/pixeval-ugoira-XXXXXXXX")
                assert re.fullmatch(r"/data/local/tmp/pixeval-ugoira-[A-Za-z0-9]+", root)
                try:
                    shell("mkdir", root+"/profile")
                    subprocess.run([*adb, "push", str(binary), root+"/check"], check=True)
                    shell("chmod", "700", root+"/check")
                    subprocess.run([*adb, "shell", "env", f"TMPDIR={root}", f"PIXEVAL_UGOIRA_OUTPUT={root}/profile",
                                    f"PIXEVAL_UGOIRA_ORIGIN=http://10.0.2.2:{server.server_port}", root+"/check", *flags],
                                   check=True, timeout=200)
                    subprocess.run([*adb, "pull", root+"/profile/downloads", str(folder/"downloads")], check=True)
                finally:
                    shell("rm", "-r", root)
            else:
                env = dict(os.environ, PIXEVAL_UGOIRA_ORIGIN=f"http://127.0.0.1:{server.server_port}",
                           PIXEVAL_UGOIRA_OUTPUT=str(folder))
                subprocess.run([str(binary), *flags], env=env, check=True, timeout=200)
            verify(folder/"downloads", files)
        finally:
            server.shutdown()
    print(serial or "host", "GIF, APNG, WebP and original ZIP: four restored queue entries, pixels, frame order and timings passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--serial")
    args = parser.parse_args()
    run(args.binary.resolve(strict=True), args.serial)
