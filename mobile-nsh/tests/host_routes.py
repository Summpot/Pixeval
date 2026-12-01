"""Check host overrides and an unauthenticated GitHub request using an isolated emulator and a local proxy."""
import argparse
from contextlib import ExitStack
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import threading
import time
from urllib.request import Request, urlopen

from chapter_turns import Device, PACKAGE, reveal, open_settings
from folder_downloads import proxy_mode, select_proxy
from mixed_flow import ROOT


def fetch_notes(d):
    d.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
    d.choose("更多")
    d.tap(reveal(d, "导航 · 设置"))
    d.tap(reveal(d, "关于与反馈"))
    d.choose("版本说明")
    d.tap(reveal(d, "读取 GitHub 最新版本说明"))


def public_notes(d):
    assert d.serial.startswith("emulator-") and d.shell("getprop", "ro.kernel.qemu") == "1"
    request = Request("https://api.github.com/repos/Pixeval/Pixeval/releases",
                      headers={"User-Agent": "Pixeval-acceptance", "Accept": "application/vnd.github+json"})
    with urlopen(request, timeout=25) as response:
        releases = json.load(response)
    expected = {}
    for item in releases:
        if not item["draft"] and not item["prerelease"]:
            tag = item["tag_name"]
            title = item["name"] or tag
            expected[tag] = " ".join((tag + " · " + title + " " + (item["body"] or "")).split())
    assert expected
    fetch_notes(d)
    width, height = d.screenshot().size
    deadline = time.monotonic() + 40
    while time.monotonic() < deadline:
        labels = [" ".join(label.split()) for label in d.screen()]
        for tag, note in expected.items():
            if note in labels:
                print(d.serial, "public GitHub release title and complete notes matched", tag)
                return
        error = next((label for label in labels if label.startswith("Error:")), None)
        if error:
            raise AssertionError(error)
        d.shell("input", "swipe", str(width // 2), str(height * 3 // 4),
                str(width // 2), str(height // 2), "320")
    raise AssertionError("The public release body did not match an independently fetched published release")


def check(d):
    assert d.serial.startswith("emulator-") and d.shell("getprop", "ro.kernel.qemu") == "1"
    assert d.shell("id", "-u") == "0"
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"
    host = "app-api.pixiv.net"
    field = host + " 的 IP 地址"
    sample = "192.0.2.45"

    def prefs():
        return json.loads(d.shell("cat", ROOT + "/profile/mobile.json"))

    def open_routes():
        d.shell("am", "start", "-S", "-W", "-n", activity)
        open_settings(d)
        d.tap(reveal(d, "API 请求设置"))
        d.tap(reveal(d, "自定义主机 IP"))
        reveal(d, field)

    def enter(clear=False):
        d.tap(reveal(d, field))
        if clear:
            d.shell("input", "keyevent", "KEYCODE_MOVE_END")
            d.shell("input", "keyevent", *(["KEYCODE_DEL"] * len(sample)))
        else:
            d.shell("input", "text", sample)
        d.shell("input", "keyevent", "4")

    def toggle():
        d.tap(reveal(d, "Pixiv 域名前置"))

    def save():
        d.tap(reveal(d, "保存主机设置"))
        reveal(d, "已保存主机设置")

    original_mode = proxy_mode(d)
    assert original_mode in ("代理模式 · 系统代理", "代理模式 · 直连")
    assert not json.loads(d.shell("sh", "-c", f"'cat {ROOT}/mobile-accounts.json 2>/dev/null || echo {{}}'")).get("active")
    before = prefs()
    assert not before.get("host_ips", {}).get(host), "Use a test profile without a host override"
    prior = before.get("domain_fronting_enabled", True)
    hit = threading.Event()
    class Proxy(BaseHTTPRequestHandler):
        def do_CONNECT(self):
            if self.path == "api.github.com:443":
                hit.set()
            self.send_error(502)
        def log_message(self, *args):
            pass

    with ExitStack() as cleanup:
        def restore():
            saved = prefs()
            if saved.get("host_ips", {}).get(host) == [sample]:
                open_routes()
                enter(clear=True)
                if saved.get("domain_fronting_enabled", True) != prior:
                    toggle()
                save()
            assert prefs().get("domain_fronting_enabled", True) == prior
            assert not prefs().get("host_ips", {}).get(host)
        cleanup.callback(restore)
        open_routes()
        enter()
        toggle()
        save()
        open_routes()
        saved = prefs()
        assert sample in d.screen() and saved["host_ips"][host] == [sample]
        assert saved["domain_fronting_enabled"] != prior
        assert saved["github_domain_fronting_enabled"] == before.get("github_domain_fronting_enabled", True)
        with ThreadingHTTPServer(("127.0.0.1", 0), Proxy) as proxy:
            threading.Thread(target=proxy.serve_forever, daemon=True).start()
            try:
                def restore_proxy():
                    mode = proxy_mode(d)
                    if mode != original_mode:
                        select_proxy(d, mode, original_mode.removeprefix("代理模式 · "))
                cleanup.callback(restore_proxy)
                select_proxy(d, proxy_mode(d), "自定义 HTTP 代理", str(proxy.server_port), host="10.0.2.2")
                fetch_notes(d)
                assert hit.wait(25), "No request for GitHub release information reached the chosen proxy"
            finally:
                proxy.shutdown()
    print(d.serial, "saved and restored a per-host IP and independent provider toggle; the GitHub request reached the selected proxy")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--public", action="store_true", help="also requires Internet access from the host and Android emulator")
    args = parser.parse_args()
    (public_notes if args.public else check)(Device(args.serial))
