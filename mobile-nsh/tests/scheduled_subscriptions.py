"""Verify cold Android JobScheduler dispatch using only synthetic vault credentials.

Build system_vault.py's VaultProbe and a copy of Pixeval with nsh package
--target android --abi x86_64 --id io.github.pixeval.vaultcheck, both with the
same test certificate. Use a rooted, unlocked emulator without VaultProbe.
The HTTP proxy returns an error to CONNECT and never forwards a request.
"""
import argparse
import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import subprocess
import threading
import time
from zipfile import ZipFile

from chapter_turns import Device, reveal
from system_vault import PACKAGE


def until(condition, message, seconds=35):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if condition():
            return
        time.sleep(.35)
    raise AssertionError(message)


def check(d, seed, candidate):
    assert d.serial.startswith("emulator-") and d.shell("getprop", "ro.kernel.qemu") == "1"
    assert "uid=0" in d.shell("id")
    for path in (seed, candidate):
        with ZipFile(path) as apk:
            assert json.loads(apk.read("assets/nsh/app.json"))["id"] == PACKAGE, "Use the dedicated test package"
    assert PACKAGE not in d.shell("pm", "list", "packages", PACKAGE), "Test package already exists"
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"
    connected, release = threading.Event(), threading.Event()
    ordinary = threading.Event()

    class Proxy(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path.endswith("/ordinary.png"):
                ordinary.set()
                body = b"ordinary transfer"
                self.send_response(200)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)
            else:
                self.send_error(404)

        def do_CONNECT(self):
            if self.path.rsplit(":", 1)[0] in ("oauth.secure.pixiv.net", "app-api.pixiv.net"):
                connected.set()
                release.wait(20)
            self.send_error(502)

        def log_message(self, *args):
            pass

    with ThreadingHTTPServer(("127.0.0.1", 0), Proxy) as proxy:
        threading.Thread(target=proxy.serve_forever, daemon=True).start()
        d.adb("install", str(seed))
        try:
            d.shell("am", "start", "-W", "-n", activity)
            d.choose("seed")
            d.wait("seed passed")
            d.adb("install", "-r", str(candidate))
            root = f"/data/user/0/{PACKAGE}/files/nsh/{PACKAGE}"
            uid = d.shell("stat", "-c", "%u", f"/data/user/0/{PACKAGE}")
            assert uid.isdigit() and int(uid) >= 10000

            def app(args, data=b""):
                return subprocess.check_output(["adb", "-s", d.serial, "shell", "-T", "su", uid, *args],
                                               input=data, timeout=35)

            profile = root + "/accounts/31/profile"
            app(["mkdir", "-p", profile])
            app(["tee", root + "/mobile-accounts.json"], json.dumps(
                {"active":31, "saved":[{"uid":31,"name":"Scheduler fixture"}]}).encode())
            app(["tee", profile + "/mobile.json"], json.dumps({
                "language":"zh-Hans", "proxy_url":f"http://10.0.2.2:{proxy.server_port}",
                "domain_fronting_enabled":False, "subscription_sync_on_foreground":False,
                "subscription_interval_seconds":60
            }).encode())
            # ADB's su changes the UID, but Android 8 does not assign the app's
            # SELinux categories to a newly created directory in that context.
            d.shell("restorecon", "-RF", f"/data/user/0/{PACKAGE}/files")

            def open_subscriptions():
                d.shell("am", "start", "-W", "-n", activity)
                width, height = d.screenshot().size
                for _ in range(8):
                    screen = d.screen()
                    if "添加订阅" in screen and "同步设置" in screen:
                        return
                    if "下载设置" in screen and "普通下载" in screen and "订阅下载" not in screen:
                        # On cold startup the asynchronously populated home cards
                        # can move between the accessibility dump and the tap.
                        d.shell("input", "keyevent", "4")
                        d.wait("本地作品流")
                    bounds = reveal(d, "订阅下载")
                    center = (bounds[1] + bounds[3]) // 2
                    if height * .18 < center < height * .75:
                        stable = d.screen().get("订阅下载")
                        if stable == bounds:
                            d.tap(bounds)
                    else:
                        start, end = (.65, .43) if center >= height * .75 else (.4, .63)
                        d.shell("input","swipe", str(width//2),str(int(height*start)),str(width//2),str(int(height*end)),"300")
                d.wait("添加订阅", "同步设置")

            def scheduled():
                result = subprocess.run(["adb", "-s", d.serial, "shell", "cmd", "jobscheduler",
                                         "get-job-state", PACKAGE, "2802"], capture_output=True, text=True, timeout=15)
                state = (result.stdout + result.stderr).lower()
                if "not found" in state or "could not find" in state or "unknown job" in state:
                    return False
                assert result.returncode == 0, state
                return True

            open_subscriptions()
            assert not scheduled(), "An older profile must opt in to background sync"
            d.choose("同步设置")
            d.choose("启用后台同步")
            d.wait("后台同步已启用", "前台自动同步已关闭")
            until(scheduled, "No periodic system job after opt-in")
            dump = d.shell("dumpsys", "jobscheduler")
            assert "PixevalSubscriptionJob" in dump
            d.shell("input", "keyevent", "3")
            def pid():
                return subprocess.run(["adb", "-s", d.serial, "shell", "pidof", PACKAGE],
                                      capture_output=True, text=True).stdout.strip()
            # Reproduce an LMK death without force-stop, which suppresses
            # scheduled jobs. Verify both process identity and the fixture UID.
            target = pid()
            assert target.isdigit() and d.shell("cat", f"/proc/{target}/cmdline").strip("\0") == PACKAGE
            assert d.shell("stat", "-c", "%u", f"/proc/{target}") == uid
            d.shell("kill", "-KILL", target)
            until(lambda: not pid(), "The test process did not exit")
            db = profile + "/pixeval.db"
            app(["sqlite3", "-bail", db], b"INSERT INTO WorkSubscriptionEntry(Id,SubscriptionType,WorkKind,Name,AvatarUrl) VALUES(57,1,0,'Fixture','local');")
            art = json.dumps({"id":91,"title":"Cold queue fixture","type":"illust","page_count":1,
                              "user":{"id":31,"name":"Fixture","account":"fixture"},
                              "image_urls":{},"create_date":"2024-01-01T00:00:00Z",
                              "meta_single_page":{"original_image_url":f"http://10.0.2.2:{proxy.server_port}/ordinary.png"}})
            dest = root + "/accounts/31/downloads/ordinary.png"
            app(["sqlite3","-bail",db], (
                f"INSERT INTO ArtworkPayloadEntry(SerializedArtwork) VALUES('{art}');"
                "INSERT INTO DownloadHistoryEntry(ArtworkPayloadEntryId,SerializeKey,Destination,State,FormatToken)"
                f" VALUES(last_insert_rowid(),'Mako.Model.Illustration','{dest}',1,'Original');").encode())
            d.shell("cmd", "jobscheduler", "run", "-f", PACKAGE, "2802")
            assert connected.wait(45), "Cold job did not fetch the test subscription through the loopback proxy"
            assert pid(), "Job did not start a process"
            assert PACKAGE not in next((line for line in d.shell("dumpsys","activity","activities").splitlines()
                                        if "mResumedActivity:" in line or "topResumedActivity=" in line), "")
            release.set()
            until(lambda: "active" not in d.shell("cmd","jobscheduler","get-job-state",PACKAGE,"2802").lower(),
                  "Job did not return its execution grant")
            assert app(["sqlite3", "-bail", db], b"SELECT count(LastSuccessfulSync) FROM WorkSubscriptionEntry;").strip() == b"0"
            assert not ordinary.is_set(), "A background discovery job resumed an unrelated ordinary transfer"
            open_subscriptions()
            assert ordinary.wait(15), "The ordinary transfer did not resume when its owner opened the app"
            d.choose("同步设置")
            d.choose("关闭后台同步")
            d.wait("后台同步已关闭")
            until(lambda: not scheduled(), "Disabling sync retained the Android job")
            print(d.serial, "periodic job registered, cold-started, used the saved account and new HTTP route, and was cancelled on opt-out")
        finally:
            release.set()
            proxy.shutdown()
            d.adb("uninstall", PACKAGE)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("seed", type=Path)
    parser.add_argument("candidate", type=Path)
    args = parser.parse_args()
    check(Device(args.serial), args.seed, args.candidate)
