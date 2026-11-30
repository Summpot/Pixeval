"""Check ordinary download recovery from kernel ENOSPC on a disposable x86_64 AVD.

With the NDK API 26 linker configured for x86_64-linux-android, run cargo test
--release --target x86_64-linux-android -p pixeval_native --test mobile_private_quota
--no-run, then pass the resulting executable and the emulator serial.
"""
import argparse
import os
import re
import subprocess
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from PIL import Image


def run(binary, serial, ndk):
    adb = ["adb", "-s", serial]
    def shell(*args):
        return subprocess.check_output([*adb, "shell", *args], text=True, timeout=60).strip()

    assert serial.startswith("emulator-") and shell("getprop", "ro.kernel.qemu") == "1"
    assert shell("id", "-u") == "0" and shell("getprop", "ro.product.cpu.abi") == "x86_64"
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        png = folder / "reference.png"
        Image.new("RGB", (32, 24), (27, 93, 149)).save(png)
        body = png.read_bytes()
        class Origin(BaseHTTPRequestHandler):
            def do_GET(self):
                if self.path != "/reference.png":
                    self.send_error(404)
                    return
                self.send_response(200)
                self.send_header("Content-Type", "image/png")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

        compiler = next((ndk / "toolchains/llvm/prebuilt").glob("*/bin/clang" + (".exe" if os.name == "nt" else "")))
        launcher = folder / "isolate"
        subprocess.run([compiler, "--target=x86_64-linux-android26", "-fPIE", "-pie",
                        Path(__file__).parent / "fixtures/quota_volume.c", "-o", launcher], check=True)
        with ThreadingHTTPServer(("127.0.0.1", 0), Origin) as server:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            root = shell("mktemp", "-d", "/data/local/tmp/pixeval-quota-XXXXXXXX")
            assert re.fullmatch(r"/data/local/tmp/pixeval-quota-[A-Za-z0-9]+", root)
            try:
                shell("mkdir", root + "/downloads")
                for local, name in [(binary, "check"), (launcher, "isolate"), (png, "reference.png")]:
                    subprocess.run([*adb, "push", local, root + "/" + name], check=True)
                shell("chmod", "700", root + "/isolate", root + "/check")
                subprocess.run([*adb, "shell", "env", "TMPDIR=" + root, "PIXEVAL_QUOTA_TEST=" + root,
                                f"PIXEVAL_QUOTA_URL=http://10.0.2.2:{server.server_port}/reference.png",
                                root + "/isolate", root + "/downloads", root + "/check", "--ignored",
                                "--exact", "retry_after_private_volume_fills", "--nocapture"], check=True, timeout=180)
            finally:
                server.shutdown()
                # The child and its private tmpfs are gone before removing the fixture.
                assert shell("ls", "-A", root + "/downloads") == ""
                shell("rm", "-r", root)
    print(serial, "kernel ENOSPC, persisted failure, retry, original bytes and adjacent file passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("serial")
    parser.add_argument("--ndk", type=Path, default=os.environ.get("ANDROID_NDK_HOME"),
                        required="ANDROID_NDK_HOME" not in os.environ)
    args = parser.parse_args()
    run(args.binary.resolve(strict=True), args.serial, args.ndk)
