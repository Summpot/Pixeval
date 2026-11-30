"""Resume ZIP and CBZ jobs in the Android queue and render each page with MuPDF.

Requires Python with Pillow and PyMuPDF, and an isolated rooted emulator.
"""
import argparse
import hashlib
from contextlib import ExitStack
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import io
import json
import subprocess
import threading
import time
import uuid
import zipfile
from PIL import Image
import pymupdf
from chapter_turns import Device, PACKAGE, reveal
from mixed_flow import ROOT


def check(d, background=False, timeout=False):
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1" or d.shell("id", "-u") != "0":
        raise RuntimeError("Use a rooted disposable emulator")
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"
    d.shell("am", "start", "-S", "-W", "-n", activity)
    d.wait("普通下载")
    uid = d.shell("stat", "-c", "%u", ROOT)
    assert uid.isdigit()
    def app(args, data=b""):
        return subprocess.run(["adb", "-s", d.serial, "shell", "-T", "su", uid, *args],
                              input=data, stdout=subprocess.PIPE, check=True, timeout=40).stdout
    def sql(q):
        return app(["sqlite3", "-bail", ROOT + "/profile/pixeval.db"], (".timeout 3000\n" + q).encode()).decode().strip()
    def wait_service(running):
        end = time.monotonic() + 20
        while time.monotonic() < end:
            service = d.shell("dumpsys", "activity", "services", PACKAGE + "/io.github.pixeval.mobile.PixevalDownloadService")
            if ("isForeground=true" in service) == running:
                return
            time.sleep(.2)
        raise AssertionError("Unexpected foreground-service state: " + service)
    token = uuid.uuid4().hex[:11]
    folder = ROOT + "/downloads/manga-" + token
    colors = [(201, 23, 17), (13, 193, 32), (22, 37, 217)]
    pages = {}
    for i, color in enumerate(colors):
        buf = io.BytesIO()
        Image.new("RGB", (48 + i, 65), color).save(buf, format="PNG")
        pages[f"/page-{i}.png"] = buf.getvalue()

    requested, release = threading.Event(), threading.Event()
    class Origin(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path not in pages:
                self.send_error(404)
                return
            if background:
                requested.set()
                if not release.wait(90):
                    self.send_error(503)
                    return
            self.send_response(200)
            self.send_header("Content-Length", str(len(pages[self.path])))
            self.end_headers()
            try:
                self.wfile.write(pages[self.path])
            except (BrokenPipeError, ConnectionResetError):
                pass
        def log_message(self, *args):
            pass

    with ThreadingHTTPServer(("127.0.0.1", 0), Origin) as server, ExitStack() as cleanup:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        cleanup.callback(server.shutdown)
        cleanup.callback(release.set)
        key = "data_sync_fgs_timeout_duration"
        if timeout:
            if int(d.shell("getprop", "ro.build.version.sdk")) < 35:
                raise RuntimeError("The dataSync timeout requires Android 15 or later")
            prev = d.shell("device_config", "get", "activity_manager", key)
            if prev == "null":
                cleanup.callback(d.shell, "device_config", "delete", "activity_manager", key)
            else:
                cleanup.callback(d.shell, "device_config", "put", "activity_manager", key, prev)
            d.shell("device_config", "put", "activity_manager", key, "8000")
        for index, ext in enumerate(("zip", "cbz")):
            requested.clear()
            release.clear()
            d.shell("am", "force-stop", PACKAGE)
            title = "Comic" + token + ext
            path = folder + "/漫画-" + str(index) + "." + ext
            payload = dict(id=int(token, 16) + index, title=title, type="manga", page_count=len(pages),
                           user=dict(id=73, name="Archive fixture", account="fixture"),
                           image_urls={}, create_date="2024-01-01T00:00:00Z",
                           meta_pages=[{"image_urls": {"original": f"http://10.0.2.2:{server.server_port}{p}"}} for p in pages])
            assert sql(f"SELECT count(*) FROM DownloadHistoryEntry WHERE Destination='{path}';") == "0"
            sql("BEGIN IMMEDIATE; INSERT INTO ArtworkPayloadEntry(SerializedArtwork) VALUES('" + json.dumps(payload) + "');"
                "INSERT INTO DownloadHistoryEntry(ArtworkPayloadEntryId,SerializeKey,Destination,State,FormatToken)"
                f" VALUES(last_insert_rowid(),'Mako.Model.Illustration','{path}',3,'{ext.title()}'); COMMIT;")
            try:
                d.shell("am", "start", "-S", "-W", "-n", activity)
                d.choose("普通下载")
                d.tap(reveal(d, "搜索标题或作品 ID"))
                d.shell("input", "text", title)
                d.shell("input", "keyevent", "4")
                d.wait(title, "恢复")
                d.choose("恢复")
                if background:
                    assert requested.wait(15), "The server received no download"
                    wait_service(True)
                    d.shell("input", "keyevent", "3")
                    if timeout and index == 1:
                        until = time.monotonic() + 55
                        while time.monotonic() < until:
                            if sql(f"SELECT State FROM DownloadHistoryEntry WHERE Destination='{path}';") == "3":
                                break
                            time.sleep(.5)
                        else:
                            raise AssertionError("The system timeout did not checkpoint the transfer")
                        wait_service(False)
                        release.set()
                        d.shell("am", "start", "-W", "-n", activity)
                        d.wait(title, "恢复")
                        d.choose("恢复")
                        print(d.serial, "Android dataSync timeout paused the transfer; user resumed it", flush=True)
                    release.set()
                end = time.monotonic() + 45
                while time.monotonic() < end:
                    state = sql(f"SELECT State FROM DownloadHistoryEntry WHERE Destination='{path}';")
                    if state == "7":
                        break
                    time.sleep(.25)
                assert state == "7", sql(f"SELECT State,ErrorMessage FROM DownloadHistoryEntry WHERE Destination='{path}';")
                if background:
                    wait_service(False)
                archive = subprocess.check_output(["adb", "-s", d.serial, "exec-out", "cat", path], timeout=40)
                assert hashlib.sha256(archive).hexdigest() == d.shell("sha256sum", path).split()[0]
                with zipfile.ZipFile(io.BytesIO(archive)) as zipped:
                    assert zipped.namelist() == [f"{i:04}.png" for i in range(len(pages))]
                    assert [zipped.read(name) for name in zipped.namelist()] == list(pages.values())
                with pymupdf.open(stream=archive, filetype="cbz") as comic:
                    assert len(comic) == len(colors)
                    for page, expected in zip(comic, colors):
                        pix = page.get_pixmap(colorspace=pymupdf.csRGB, alpha=False)
                        assert tuple(pix.pixel(pix.width // 2, pix.height // 2)) == expected
                print(d.serial, ext.upper(), "original page order, bytes, and MuPDF rendered colors verified", flush=True)
            finally:
                release.set()
                d.shell("am", "force-stop", PACKAGE)
                sql("BEGIN IMMEDIATE; DELETE FROM ArtworkPayloadEntry WHERE ArtworkPayloadEntryId IN "
                    f"(SELECT ArtworkPayloadEntryId FROM DownloadHistoryEntry WHERE Destination='{path}'); "
                    f"DELETE FROM DownloadHistoryEntry WHERE Destination='{path}'; COMMIT;")
                app(["rm", "-f", path])
        app(["rmdir", folder])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--background", action="store_true", help="press Home during each user-started transfer")
    parser.add_argument("--timeout", action="store_true", help="also exercise the Android 15+ dataSync time limit")
    args = parser.parse_args()
    check(Device(args.serial), args.background or args.timeout, args.timeout)
