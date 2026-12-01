"""Exercise cross-profile downloads, reader state and staged shares in the offline Android app."""

import argparse
import hashlib
import io
import json
import shlex
import subprocess
import uuid
from contextlib import ExitStack
from pathlib import Path
from zipfile import ZipFile

from activity_isolation import (
    A,
    B,
    gate_status,
    home,
    open_work,
    read_database,
    verified_package,
    wait_until,
)
from chapter_turns import Device, reveal, open_downloads
from offline_candidate import PACKAGE
from offline_responses import responses
from offline_social import DEFERRED_READER, account, app_file, blocked_fixtures, recording
from PIL import Image, ImageChops, ImageStat, PngImagePlugin
from social_flows import start, type_in


def choose_account(d, old, new):
    home(d)
    d.tap(reveal(d, "账号 · " + old))
    d.tap(reveal(d, new))
    reveal(d, "账号 · " + new)


def png(color, serial):
    buf = io.BytesIO()
    meta = PngImagePlugin.PngInfo()
    meta.add_text("fixture", str(serial))
    Image.new("RGB", (480, 600), color).save(buf, format="PNG", pnginfo=meta)
    return buf.getvalue()


def detail(routes, owner, work, urls):
    source = next(item for item in routes if item["name"] == "detail-71")
    first = source["replies"][0][1]["illust"]
    media = lambda u: {"medium": u, "original": u}
    data = dict(
        first,
        id=work,
        title=f"Owner {owner} work {work}",
        width=480,
        height=600,
        type="manga" if len(urls) > 1 else "illust",
        page_count=len(urls),
        image_urls={},
        meta_single_page={"original_image_url": urls[0]},
        meta_pages=[{"image_urls": media(url)} for url in urls] if len(urls) > 1 else [],
    )
    routes.insert(
        0,
        dict(
            source,
            name=f"work-{owner}-{work}",
            bearer="offline-access" if owner == 42 else "offline-premium-access",
            query={"illust_id": str(work)},
            replies=[(200, {"illust": data})],
        ),
    )


def image_route(routes, name, path, replies, gate=None):
    route = {"name": name, "method": "GET", "host": "i.pximg.net", "path": path, "replies": replies}
    if gate is not None:
        route["gate"] = gate
    routes.insert(0, route)
    return "https://i.pximg.net" + path


def work_page(d, owner, work):
    open_work(d, work)
    d.wait(f"Owner {owner} work {work}")


def queue_work(d, owner, work):
    work_page(d, owner, work)
    d.tap(reveal(d, "下载此作品"))
    reveal(d, "已加入普通下载")


def queue(d):
    home(d)
    open_downloads(d)
    d.tap(reveal(d, "普通下载"))


def history(d, owner, work):
    sql = f"""SELECT h.Destination,h.State FROM DownloadHistoryEntry h JOIN ArtworkPayloadEntry p USING(ArtworkPayloadEntryId)
        WHERE instr(p.SerializedArtwork,'work {int(work)}"')>0;"""
    return read_database(d, owner, sql)


def file_hash(d, path):
    raw = subprocess.check_output(
        ["adb", "-s", d.serial, "shell", "-T", "sh"], input=("sha256sum " + shlex.quote(path) + "\n").encode()
    )
    return raw.decode().split()[0]


def matches_file(d, owner, expected):
    base = f"{d.data_root}/accounts/{owner}/downloads"
    paths = d.shell("find", base, "-type", "f").splitlines()
    return [p for p in paths if file_hash(d, p) == hashlib.sha256(expected).hexdigest()]


def outcome(d, gate):
    return wait_until(lambda: gate_status(d, gate, "delivered", "receiver-dropped"), "Reply not released")


def release(d, gate):
    app_file(d, "write", f"release-{gate}", b"1")
    return outcome(d, gate)


def check_download(d, out, proof, work, routes):
    wanted = {42: png((work % 100, 51, 125), work), 44: png((25, work % 100, 123), work)}
    gates = {42: work + 10, 44: work + 11}
    for owner in (42, 44):
        url = image_route(
            routes,
            f"download-{owner}",
            f"/ownership/{work}/{owner}/image.png",
            [(200, {"fixture_png": list(wanted[owner])})],
            gates[owner],
        )
        detail(routes, owner, work, [url])
    with recording(d, out / "requests.tsv", routes):
        account(d, B, "offline-premium")
        account(d, A, "offline-refresh")
        queue_work(d, 42, work)
        wait_until(lambda: gate_status(d, gates[42], "waiting"), "A download did not start")
        choose_account(d, A, B)
        queue_work(d, 44, work)
        wait_until(lambda: gate_status(d, gates[44], "waiting"), "B download did not start")
        assert release(d, gates[44]) == "delivered"
        queue(d)
        d.wait(f"Owner 44 work {work}", "已完成")
        b = matches_file(d, 44, wanted[44])
        assert b and not matches_file(d, 44, wanted[42]), b
        proof["late_a"] = release(d, gates[42])
        proof["history_a"] = history(d, 42, work)
        proof["history_b"] = history(d, 44, work)
        assert len(proof["history_b"]) == 1 and proof["history_b"][0].endswith("|7")
        assert proof["late_a"] == "receiver-dropped"
        assert len(proof["history_a"]) == 1 and proof["history_a"][0].endswith("|3")
        assert matches_file(d, 44, wanted[44]) == b and not matches_file(d, 44, wanted[42])
        assert not matches_file(d, 42, wanted[44])
        d.screenshot().save(out / "b-complete.png")
        proof["b_files"] = b
        proof["b_sha256"] = hashlib.sha256(wanted[44]).hexdigest()


def check_group(d, out, proof, work, routes):
    good = png((70, work % 110, 16), work)
    bad = png((85, 41, work % 100), work)
    slow = image_route(
        routes, "last-page", f"/group/{work}/p1.png", [(200, {"fixture_png": list(good)})], work + 10
    )
    fail = image_route(
        routes, "timeout-page", f"/group/{work}/p0.png", [(504, {})] * 3 + [(200, {"fixture_png": list(bad)})]
    )
    detail(routes, 42, work, [fail, slow])
    with recording(d, out / "requests.tsv", routes):
        account(d, A, "offline-refresh")
        queue_work(d, 42, work)
        wait_until(lambda: gate_status(d, work + 10, "waiting"), "Companion page did not start")
        queue(d)
        wait_until(
            lambda: app_file(d, "read", "requests.tsv").count(b"timeout-page\t504") == 3,
            "Timeout was not retried three times",
        )
        type_in(d, "搜索标题或作品 ID", str(work))
        d.wait(f"Owner 42 work {work}", "暂停")

        def active_timeout():
            labels = list(d.screen())
            return (
                labels
                if "暂停" in labels
                and any(t.startswith("下载中") for t in labels)
                and any("504" in t for t in labels)
                else None
            )

        proof["mid_row"] = wait_until(active_timeout, "Group did not remain active with a failed page")
        assert "重试下载" not in proof["mid_row"] and "下载失败" not in proof["mid_row"]
        d.screenshot().save(out / "active-with-timeout.png")
        assert release(d, work + 10) == "delivered"
        proof["failed_row"] = list(d.wait(f"Owner 42 work {work}", "下载失败", "重试下载"))
        d.choose("重试下载")
        proof["completed_row"] = list(d.wait(f"Owner 42 work {work}", "已完成"))
        trace = app_file(d, "read", "requests.tsv")
        assert trace.count(b"last-page\t200") == 1 and trace.count(b"timeout-page\t200") == 1
        proof["history"] = history(d, 42, work)
        assert proof["history"][0].endswith("|7")
        d.screenshot().save(out / "retried-group.png")


def check_progress(d, out, proof, work, routes):
    base = next(r for r in routes if r["name"] == "novel-81")
    content = next(r for r in routes if r["name"] == "text-81")
    book = dict(base["replies"][0][1]["novel"], id=work, title=f"Positions {work}")
    source = dict(content["replies"][0][1]["novel"], id=work, title=book["title"], marker={"page": 1})
    source.pop("seriesNavigation", None)
    source["text"] = "[newpage]".join(
        "\n".join(f"Chapter {page} paragraph {i}. This is a numbered fixture line." for i in range(1, 61))
        for page in (1, 2, 3)
    )
    routes[:0] = [
        dict(base, name="same-novel", query={"novel_id": str(work)}, replies=[(200, {"novel": book})]),
        dict(content, name="same-text", query={"id": str(work)}, replies=[(200, {"novel": source})]),
    ]
    marker = next(r for r in routes if r["name"] == "save-third-page")
    for owner, page in [(42, 2), (44, 2), (44, 3)]:
        route = dict(
            marker,
            name=f"marker-{owner}-{page}",
            bearer="offline-access" if owner == 42 else "offline-premium-access",
            form={"novel_id": str(work), "page": str(page)},
        )
        if owner == 42:
            route["gate"] = work
        routes.insert(0, route)

    def reader(offline, expected):
        d.shell(
            "am",
            "start",
            "-W",
            "-a",
            "android.intent.action.VIEW",
            "-d",
            f"pixeval://novel/{work}",
            "-p",
            PACKAGE,
        )
        d.tap(reveal(d, "阅读缓存正文" if offline else "在线阅读小说"))
        d.wait(f"目录 · {expected} / 3")

    def scrolled_page(page):
        footer = d.wait(f"目录 · {page} / 3")["打开小说目录"]
        x = str((footer[0] + footer[2]) // 2)
        initial = d.article()
        d.shell("input", "swipe", x, str(int(footer[1] * 0.8)), x, str(int(footer[1] * 0.3)), "450")
        # Wait for the gesture and WebView scroll notification to settle.
        d.wait(f"目录 · {page} / 3")
        reference = d.article()
        assert ImageStat.Stat(ImageChops.difference(initial, reference)).mean[0] > 1
        reference.save(out / f"page-{page}-before-switch.png")
        return reference

    def restored_paragraph(reference):
        w, h = reference.size
        inner = reference.crop((0, 4, w, h - 4))

        def matches():
            image = d.article()
            return any(
                ImageStat.Stat(ImageChops.difference(inner, image.crop((0, 4 + dy, w, h - 4 + dy)))).mean[0]
                <= 1
                for dy in range(-4, 5)
            )

        wait_until(matches, "Restored paragraph differs from the position before switching")

    with recording(d, out / "requests.tsv", routes):
        account(d, B, "offline-premium")
        account(d, A, "offline-refresh")
        reader(False, 1)
        d.choose("下一页")
        d.wait("目录 · 2 / 3")
        wait_until(lambda: gate_status(d, work, "waiting"), "A marker was not held")
        paragraph_a = scrolled_page(2)
        choose_account(d, A, B)
        reader(False, 1)
        d.choose("下一页")
        d.wait("目录 · 2 / 3")
        d.choose("下一页")
        d.wait("目录 · 3 / 3")
        wait_until(
            lambda: b"marker-44-3" in app_file(d, "read", "requests.tsv"), "B marker was not submitted"
        )
        paragraph_b = scrolled_page(3)
        proof["late_a"] = release(d, work)
        assert proof["late_a"] == "receiver-dropped"
        d.wait("目录 · 3 / 3")
        # Profile close flushes the optional text cache. Exercise local positions
        # with no cloud marker override when reopening each copy after restart.
        choose_account(d, B, A)
        start(d)
        reveal(d, "账号 · " + A)
        reader(True, 2)
        restored_paragraph(paragraph_a)
        d.screenshot().save(out / "a-cached-page2.png")
        choose_account(d, A, B)
        start(d)
        reveal(d, "账号 · " + B)
        reader(True, 3)
        restored_paragraph(paragraph_b)
        d.screenshot().save(out / "b-cached-page3.png")
        proof["restored_pages"] = {"42": 2, "44": 3}


def read_color(d, color, evidence=None):
    def visible():
        raw = subprocess.check_output(["adb", "-s", d.serial, "exec-out", "screencap", "-p"])
        image = Image.open(io.BytesIO(raw)).convert("RGB")
        image.thumbnail((120, 200), Image.Resampling.NEAREST)
        count = sum(n for n, pixel in image.getcolors(image.width * image.height) if pixel == color)
        if count <= 80:
            return None
        if evidence:
            evidence.write_bytes(raw)
        return count

    return wait_until(visible, "Expected decoded color " + str(color), 20)


def check_media(d, out, proof, work, routes):
    colors = {42: (201, 39, 49), 44: (27, 178, work % 100 + 30)}
    for owner, color in colors.items():
        url = image_route(
            routes,
            f"original-{owner}",
            f"/ownership/{work}/{owner}/original.png",
            [(200, {"fixture_png": list(png(color, work))})],
        )
        detail(routes, owner, work, [url])

    def gallery(owner):
        work_page(d, owner, work)
        d.tap(reveal(d, "在线查看作品"))
        d.choose("阅读第 1 页")
        d.wait("阅读画面")
        read_color(d, colors[owner])

    def zoom():
        l, t, r, b = d.wait("阅读画面")["阅读画面"]
        x, y = (l + r) // 2, (t + b) // 2
        d.shell(f"input tap {x} {y}; input tap {x} {y}")

    def share(owner):
        d.choose("id:reader-share")
        d.tap(reveal(d, "分享本页"))
        foreground = wait_until(
            lambda: next(
                (
                    l.strip()
                    for l in d.shell("dumpsys", "activity", "activities").splitlines()
                    if ("mResumedActivity" in l or "topResumedActivity" in l)
                    and ("ChooserActivity" in l or "IntentResolver" in l)
                ),
                None,
            ),
            "System chooser did not open",
        )
        root = f"{d.data_root}/cache/shared-pages/accounts/{owner}"
        files = d.shell("find", root, "-type", "f").splitlines()
        digest = hashlib.sha256(png(colors[owner], work)).hexdigest()
        paths = [path for path in files if file_hash(d, path) == digest]
        assert len(paths) == 1, (paths, files)
        grants = [
            line.strip()
            for line in d.shell("dumpsys", "activity", "permissions").splitlines()
            if "content://" in line and PACKAGE in line
        ]
        proof[f"share_{owner}"] = {
            "chooser": foreground,
            "path": paths[0],
            "sha256": digest,
            "uri_grants": grants,
        }
        if owner == 42:
            # Hold the real URI grant in a separate task, without opening the stream yet.
            d.tap(reveal(d, "Pixeval pending stream"))
            d.wait("Read pending fixture")
            d.shell("input", "keyevent", "KEYCODE_HOME")
            d.shell(
                "am",
                "start",
                "-a",
                "android.intent.action.MAIN",
                "-c",
                "android.intent.category.LAUNCHER",
                "-f",
                "0x10200000",
                "-n",
                PACKAGE + "/com.longbridge.nsh.AppActivity",
            )
        else:
            d.shell("input", "keyevent", "4")
        d.wait("id:reader-share-sheet")
        d.shell("input", "keyevent", "4")
        d.wait("阅读画面")
        return paths[0]

    with recording(d, out / "requests.tsv", routes), ExitStack() as cleanup:
        app_file(d, "write", "decode-events.tsv", b"")
        cleanup.callback(
            lambda: (out / "decode-events.tsv").write_bytes(app_file(d, "read", "decode-events.tsv"))
        )
        account(d, B, "offline-premium")
        account(d, A, "offline-refresh")
        gallery(42)
        staged_a = share(42)
        app_file(d, "write", "arm-decode", str(work).encode())
        zoom()

        def event(gate, name):
            return f"{gate}\t{name}" in app_file(d, "read", "decode-events.tsv").decode().splitlines()

        wait_until(lambda: event(work, "decoded"), "A original did not finish decoding")
        choose_account(d, A, B)
        gallery(44)
        staged_b = share(44)
        assert staged_a != staged_b
        assert file_hash(d, staged_a) == proof["share_42"]["sha256"]
        assert file_hash(d, staged_b) == proof["share_44"]["sha256"]
        app_file(d, "write", "arm-decode", str(work + 1).encode())
        zoom()
        wait_until(lambda: event(work + 1, "decoded"), "B original did not finish decoding")
        app_file(d, "write", f"release-decode-{work + 1}", b"yes")
        wait_until(lambda: event(work + 1, "accepted"), "B decoded pixels were not installed")
        read_color(d, colors[44])
        app_file(d, "write", f"release-decode-{work}", b"yes")
        wait_until(lambda: event(work, "discarded"), "Old decoded pixels were not discarded")
        proof["b_visible_pixels_after_late_decode"] = read_color(d, colors[44], out / "b-after-late-decode.png")
        proof["b_expected_rgb"] = colors[44]
        proof["late_a"] = "discarded"
        # Reuse the recipient task with its original grant, without resending A's URI.
        d.shell("am", "start", "-a", "android.intent.action.MAIN", "-n", DEFERRED_READER + "/.PendingRead")
        d.choose("Read pending fixture")
        d.wait(proof["share_42"]["sha256"])
        proof["deferred_receiver_sha256"] = proof["share_42"]["sha256"]
        d.screenshot().save(out / "recipient-read-after-switch.png")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("apk", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("case", choices=SCENARIOS)
    parser.add_argument(
        "--recipient", type=Path, help="reference permissionless receiver APK required for media"
    )
    args = parser.parse_args()
    d = Device(args.serial, PACKAGE)
    proof = verified_package(d, args.apk)
    with ZipFile(args.apk) as archive:
        if b"decode-events.tsv" not in archive.read("lib/x86_64/libnsh.so"):
            raise RuntimeError("Offline APK lacks the post-decode probe")
    packages = [PACKAGE]
    if args.case == "media":
        if not args.recipient or not args.recipient.is_file():
            raise RuntimeError("Missing reference permissionless receiver APK")
        with ZipFile(args.recipient) as apk:
            if b"Read pending fixture" not in apk.read("classes.dex"):
                raise RuntimeError("Wrong deferred receiver")
        installed = d.shell("pm", "path", DEFERRED_READER)
        if not installed.startswith("package:") or "\n" in installed:
            raise RuntimeError("Dedicated receiver not installed")
        expected = hashlib.sha256(args.recipient.read_bytes()).hexdigest()
        if file_hash(d, installed.removeprefix("package:")) != expected:
            raise RuntimeError("Installed receiver differs from reference APK")
        details = d.shell("dumpsys", "package", DEFERRED_READER)
        if "android.permission.INTERNET" in details:
            raise RuntimeError("Receiver cannot have Internet permission")
        packages.append(DEFERRED_READER)
        proof["receiver_apk_sha256"] = expected
    args.output.mkdir(parents=True, exist_ok=False)
    work = 100000 + int(uuid.uuid4().hex[:9], 16)
    proof.update(
        serial=d.serial,
        case=args.case,
        api=d.shell("getprop", "ro.build.version.sdk"),
        work=work,
        passed=False,
    )
    try:
        with blocked_fixtures(d, packages) as guards, ExitStack() as cleanup:
            proof["fixture_guards"] = guards
            uid, rules = guards[PACKAGE]
            proof.update(test_uid=uid, first_output_rules=rules)
            app_file(d, "write", "gate-events.tsv", b"")
            cleanup.callback(
                lambda: (args.output / "gate-events.tsv").write_bytes(app_file(d, "read", "gate-events.tsv"))
            )
            SCENARIOS[args.case](d, args.output, proof, work, responses())
        proof["passed"] = True
    finally:
        (args.output / "result.json").write_text(json.dumps(proof, indent=2) + "\n", encoding="utf8")
    print(d.serial, args.case, "passed", flush=True)


SCENARIOS = {
    "download": check_download,
    "group": check_group,
    "progress": check_progress,
    "media": check_media,
}
if __name__ == "__main__":
    main()
