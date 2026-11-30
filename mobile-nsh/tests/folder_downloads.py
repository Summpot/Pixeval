"""Resume and reset a real subscription folder on a disposable userdebug emulator."""
import argparse
import base64
import hashlib
import io
import json
import subprocess
import threading
import time
import uuid
from contextlib import ExitStack
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from PIL import Image

from chapter_turns import Device, PACKAGE, reveal
from mixed_flow import ROOT


def proxy_mode(d):
    d.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
    d.tap(reveal(d, "API 请求设置"))
    labels = ["代理模式 · " + mode for mode in ["系统代理", "直连", "自定义 HTTP 代理"]]
    reveal(d, *labels)
    return next(label for label in d.screen() if label in labels)


def select_proxy(d, previous, mode, port=None, host="127.0.0.1"):
    d.tap(reveal(d, previous))
    d.choose(mode)
    if port:
        d.tap(reveal(d, "HTTP 代理地址"))
        d.shell("input", "text", host + ":" + port)
        d.shell("input", "keyevent", "4")
    d.tap(reveal(d, "保存代理设置"))
    reveal(d, "已保存代理设置")
    assert proxy_mode(d) == "代理模式 · " + mode


def check(d, use_proxy=False, export_root=None, system_proxy=False):
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1" or d.shell("id", "-u") != "0":
        raise RuntimeError("Use a rooted, isolated Android test emulator")
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"
    d.shell("am", "start", "-S", "-W", "-n", activity)
    d.wait("普通下载")
    d.shell("am", "force-stop", PACKAGE)
    uid = d.shell("stat", "-c", "%u", ROOT)
    assert uid.isdigit()

    def as_app(args, data=b""):
        return subprocess.run(["adb", "-s", d.serial, "shell", "-T", "su", uid, *args],
                              input=data, stdout=subprocess.PIPE, timeout=30, check=True).stdout

    def sql(query):
        return as_app(["sqlite3", "-bail", ROOT + "/profile/pixeval.db"],
                      (".timeout 3000\n" + query).encode()).decode().strip()

    first = int(uuid.uuid4().hex[:11], 16)
    other = first + 1
    folder = ROOT + "/downloads/Group-" + str(first)
    ids = [first * 10 + i for i in range(3)]
    paths = [folder + "/" + str(work) + ".png" for work in ids]
    keys = ",".join("'" + str(work) + "'" for work in ids)
    assert sql(f"SELECT count(*) FROM WorkSubscriptionEntry WHERE Id IN ({first},{other});") == "0"
    assert sql(f"SELECT count(*) FROM SubscriptionDownloadHistoryEntry WHERE ArtworkId IN ({keys});") == "0"
    public_dir = export_root + "/Group-" + str(first) if export_root else None
    public = [public_dir + "/" + str(work) + ".png" for work in ids] if public_dir else []
    data = {}
    requests = []
    listeners = []
    origin = "http://group-" + str(first) + ".invalid" if use_proxy or system_proxy else ""

    def png(color):
        encoded = io.BytesIO()
        Image.new("RGB", (17, 23), color).save(encoded, format="PNG")
        return encoded.getvalue()

    first_version = png("purple")

    class Source(BaseHTTPRequestHandler):
        def do_GET(self):
            # A real HTTP proxy receives the absolute request target.
            name = self.path.removeprefix(origin) if origin and self.path.startswith(origin + "/") else self.path
            content = data.get(name) if not origin or self.path.startswith(origin + "/") else None
            if content is None:
                self.send_error(404)
                return
            requests.append(name)
            listeners.append(self.server.server_port)
            self.send_response(200)
            self.send_header("Content-Length", str(len(content)))
            self.end_headers()
            self.wfile.write(content)

        def log_message(self, *args):
            pass

    def open_folder():
        d.shell("am", "start", "-S", "-W", "-n", activity)
        d.tap(reveal(d, "订阅下载"))
        d.tap(reveal(d, "展开文件夹 " + str(first)))

    def action(name, confirm=None):
        d.tap(reveal(d, "文件夹下载操作"))
        d.choose(name)
        if confirm is not None:
            screen = d.wait("返回", name)
            d.tap(screen[name if confirm else "返回"])

    def expect_bytes(path, expected):
        end = time.monotonic() + 25
        digest = hashlib.sha256(expected).hexdigest()
        while time.monotonic() < end:
            observed = as_app(["sh", "-c", "'test -f " + path + " && sha256sum " + path + " || true'"]).decode().split()
            if observed and observed[0] == digest:
                return
            time.sleep(.25)
        state = sql(f"SELECT State,ErrorMessage FROM SubscriptionDownloadHistoryEntry WHERE Destination='{path}';")
        raise RuntimeError(f"Expected {digest}, saw {observed[:1]}, state {state}, requests {requests}")

    def exported(path, expected):
        end = time.monotonic() + 40
        while time.monotonic() < end:
            digest = d.shell("sh", "-c", "'if test -f " + path + "; then sha256sum " + path + "; fi'").split()
            if digest and digest[0] == hashlib.sha256(expected).hexdigest():
                return
            time.sleep(.25)
        raise AssertionError("Automatic copy did not match: " + path)

    with ThreadingHTTPServer(("127.0.0.1", 0), Source) as server, ExitStack() as cleanup:
        if system_proxy:
            # The emulator exposes host loopback at 10.0.2.2. Android also sends
            # its own connectivity probes through a device-wide proxy.
            port = str(server.server_port)
        else:
            port = d.adb("reverse", "tcp:0", "tcp:" + str(server.server_port)).strip()
            assert port.isdigit()
            cleanup.callback(d.adb, "reverse", "--remove", "tcp:" + port)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        cleanup.callback(server.shutdown)
        if use_proxy or system_proxy:
            original = proxy_mode(d)
            if original not in ["代理模式 · 系统代理", "代理模式 · 直连"]:
                raise RuntimeError("Use a test profile without an existing custom proxy")
            def restore_proxy():
                current = proxy_mode(d)
                if original != current:
                    select_proxy(d, current, original.removeprefix("代理模式 · "))
            cleanup.callback(restore_proxy)
            if system_proxy:
                keys_to_restore = ("http_proxy", "global_http_proxy_host", "global_http_proxy_port",
                                   "global_http_proxy_exclusion_list", "global_proxy_pac_url")
                before = {k: d.shell("settings", "get", "global", k) for k in keys_to_restore}
                if (before["http_proxy"] not in ("null", "", ":0") or
                    any(before[k] not in ("null", "") for k in ("global_http_proxy_host", "global_proxy_pac_url"))):
                    raise RuntimeError("Use an isolated emulator without an existing system proxy")
                def restore_system():
                    d.shell("settings", "put", "global", "http_proxy", ":0")
                    for key, old in before.items():
                        if old == "null":
                            d.shell("settings", "delete", "global", key)
                        else:
                            d.shell("settings", "put", "global", key, old or "''")
                cleanup.callback(restore_system)
                if original != "代理模式 · 系统代理":
                    select_proxy(d, original, "系统代理")
                other_server = cleanup.enter_context(ThreadingHTTPServer(("127.0.0.1", 0), Source))
                other_port = str(other_server.server_port)
                threading.Thread(target=other_server.serve_forever, daemon=True).start()
                cleanup.callback(other_server.shutdown)
                d.shell("settings", "put", "global", "http_proxy", "10.0.2.2:" + port)
            else:
                select_proxy(d, original, "自定义 HTTP 代理", port)
            d.shell("am", "force-stop", PACKAGE)
        as_app(["mkdir", folder])
        try:
            as_app(["sh", "-c", "'base64 -d > " + paths[1] + "'"], base64.b64encode(first_version))
            d.shell("restorecon", "-RF", folder)
            statements = ["BEGIN IMMEDIATE;"]
            for source in [first, other]:
                statements.append(f"INSERT INTO WorkSubscriptionEntry(Id,SubscriptionType,WorkKind) VALUES({source},1,0);")
            for i, (work, path, state) in enumerate(zip(ids, paths, [3, 7, 3])):
                name = "/" + str(work) + ".png"
                data[name] = png(["red", "green", "blue"][i])
                art = dict(id=work, title="Group " + str(work), type="illust", page_count=1, image_urls={},
                           user=dict(id=9, name="Fixture", account="fixture"), create_date="2024-01-01T00:00:00Z",
                           meta_single_page=dict(original_image_url=(origin or f"http://127.0.0.1:{port}") + name))
                source = first if i < 2 else other
                statements.append("INSERT INTO ArtworkPayloadEntry(SerializedArtwork) VALUES('" + json.dumps(art) + "');")
                statements.append("INSERT INTO SubscriptionDownloadHistoryEntry(ArtworkPayloadEntryId,SerializeKey,Destination,"
                    "State,FormatToken,WorkSubscriptionId,ArtworkId) VALUES(last_insert_rowid(),'Mako.Model.Illustration',"
                    f"'{path}',{state},'Original',(SELECT HistoryEntryId FROM WorkSubscriptionEntry WHERE Id={source}),'{work}');")
            sql("\n".join(statements) + "\nCOMMIT;")
            open_folder()
            if public:
                exported(public[1], first_version)
                assert d.shell("ls", "-1", public_dir) == str(ids[1]) + ".png"
            action("恢复整组")
            names = ["/" + str(work) + ".png" for work in ids]
            expect_bytes(paths[0], data[names[0]])
            expect_bytes(paths[1], first_version)
            if public:
                exported(public[0], data[names[0]])
                # A restart must respect user edits to an already published file.
                d.shell("sh","-c", "'echo external-edit > " + public[1] + "'")
            open_folder()
            action("重置整组下载", False)
            assert requests == [names[0]]
            if system_proxy:
                assert listeners == [server.server_port], listeners
                pid = d.shell("pidof", PACKAGE)
                d.shell("settings", "put", "global", "http_proxy", "10.0.2.2:" + other_port)
            if public:
                assert d.shell("cat", public[1]) == "external-edit"
            data[names[0]] = png("orange")
            action("重置整组下载", True)
            expect_bytes(paths[0], data[names[0]])
            expect_bytes(paths[1], data[names[1]])
            if public:
                exported(public[0], data[names[0]])
                exported(public[1], data[names[1]])
                assert set(d.shell("ls", "-1", public_dir).splitlines()) == {str(ids[0])+".png", str(ids[1])+".png"}
                print(d.serial, "automatic export recovered history, published live downloads, retained an external edit on restart, and replaced regenerated pages", flush=True)
            assert requests.count(names[0]) == 2 and requests.count(names[1]) == 1 and names[2] not in requests
            if system_proxy:
                assert pid == d.shell("pidof", PACKAGE)
                assert listeners == [server.server_port, other_server.server_port, other_server.server_port], listeners
                print(d.serial, "running process honored the changed Android system proxy on both regenerated files")
            open_folder()
            rows = sql(f"SELECT State FROM SubscriptionDownloadHistoryEntry WHERE ArtworkId IN ('{ids[0]}','{ids[1]}','{ids[2]}') ORDER BY ArtworkId;")
            assert rows.splitlines() == ["7", "7", "3"], rows
            print(d.serial, "folder resume, cancelled and confirmed reset, exact bytes, restart and untouched sibling folder passed")
        finally:
            d.shell("am", "force-stop", PACKAGE)
            # Only these random, test-owned IDs and paths are removed.
            sql(f"BEGIN IMMEDIATE; DELETE FROM ArtworkPayloadEntry WHERE ArtworkPayloadEntryId IN "
                f"(SELECT ArtworkPayloadEntryId FROM SubscriptionDownloadHistoryEntry WHERE ArtworkId IN ({keys})); "
                f"DELETE FROM SubscriptionDownloadHistoryEntry WHERE ArtworkId IN ({keys}); "
                f"DELETE FROM WorkSubscriptionEntry WHERE Id IN ({first},{other}); COMMIT;")
            as_app(["rm", "-f", *paths])
            as_app(["rmdir", folder])
            if public:
                d.shell("rm", "-f", *public[:2])
                d.shell("sh", "-c", "'if test -d " + public_dir + "; then rmdir " + public_dir + "; fi'")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--proxy", action="store_true", help="require each download to use the in-app custom HTTP proxy")
    modes.add_argument("--system-proxy", action="store_true", help="switch Android's system proxy between two test servers")
    args = parser.parse_args()
    check(Device(args.serial), args.proxy, system_proxy=args.system_proxy)
