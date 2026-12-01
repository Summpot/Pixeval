"""Check a signed guest Release APK using local files and an unreachable on-device port."""

import argparse
import base64
import hashlib
import io
import json
import re
import shlex
import subprocess
import uuid
from pathlib import Path
from zipfile import ZipFile

from PIL import Image
from chapter_turns import BOOK, PACKAGE, Device, open_epub, reveal, open_downloads
from offline_social import blocked_uids
from social_flows import start, type_in


def digest(data):
    return hashlib.sha256(data).hexdigest()


def queue(d, out, proof):
    tag = uuid.uuid4().hex[:10]
    title = "Release" + tag
    path = d.data_root + "/downloads/" + title + "/restored.cbz"
    stage = path + ".pages.pixevaldownloading"
    uid = proof["test_uid"]

    def as_app(*args, data=b""):
        return subprocess.run(
            ["adb", "-s", d.serial, "shell", "-T", "su", uid, *args],
            input=data,
            stdout=subprocess.PIPE,
            check=True,
        ).stdout

    def sql(statement):
        return (
            as_app(
                "sqlite3",
                "-bail",
                d.data_root + "/profile/pixeval.db",
                data=(".timeout 3000\n" + statement).encode(),
            )
            .decode()
            .strip()
        )

    def install_page(index):
        dest = f"{stage}/{index:04}.png"
        # Windows adb shell can translate binary stdin. Only transfer ASCII
        # through the shell, then verify the final bytes on the device.
        as_app(
            "sh", "-c", shlex.quote("base64 -d > " + shlex.quote(dest)), data=base64.b64encode(pages[index])
        )
        d.shell("restorecon", "-F", d.data_root + "/downloads/" + title, stage, dest)
        assert (
            d.shell("ls", "-Zd", dest).split()[0]
            == d.shell("ls", "-Zd", d.data_root + "/downloads").split()[0]
        )
        assert d.shell("sha256sum", dest).split()[0] == digest(pages[index])

    def find_row(action):
        start(d)
        open_downloads(d)
        d.tap(reveal(d, "普通下载"))
        reveal(d, "搜索标题或作品 ID")
        type_in(d, "搜索标题或作品 ID", title)
        d.wait(title, action)

    pages = []
    for color in ((42, 76, 55), (161, 52, 28)):
        buf = io.BytesIO()
        Image.new("RGB", (64, 48), color).save(buf, format="PNG")
        pages.append(buf.getvalue())
    start(d)
    reveal(d, "账号 · 本地访客")
    d.shell("am", "force-stop", PACKAGE)
    assert sql(f"SELECT count(*) FROM DownloadHistoryEntry WHERE Destination='{path}';") == "0"
    as_app("mkdir", "-p", stage)
    install_page(1)
    # There is no HTTP server and the entire application UID is blocked. One real
    # transfer fails locally, while the other page is already present on disk.
    payload = dict(
        id=int(tag, 16),
        title=title,
        type="manga",
        page_count=2,
        user=dict(id=73, name="Local", account="local"),
        image_urls={},
        create_date="2024-01-01T00:00:00Z",
        meta_pages=[{"image_urls": {"original": f"http://127.0.0.1:1/page-{i}.png"}} for i in range(2)],
    )
    sql(
        "BEGIN IMMEDIATE; INSERT INTO ArtworkPayloadEntry(SerializedArtwork) VALUES('"
        + json.dumps(payload)
        + "');"
        "INSERT INTO DownloadHistoryEntry(ArtworkPayloadEntryId,SerializeKey,Destination,State,FormatToken)"
        f" VALUES(last_insert_rowid(),'Mako.Model.Illustration','{path}',3,'Cbz'); COMMIT;"
    )
    find_row("恢复")
    d.choose("恢复")
    proof["failure_labels"] = list(d.wait(title, f"id:queue-state-{int(tag, 16)}-error", "重试下载"))
    d.screenshot().save(out / "queue-failed.png")
    state = f"SELECT State FROM DownloadHistoryEntry WHERE Destination='{path}';"
    assert sql(state) == "5"
    assert d.shell("sha256sum", stage + "/0001.png").split()[0] == digest(pages[1])
    # Supply the missing local page while the application is stopped. Reload the
    # persisted failed row, then use the queue's Retry action without a server.
    d.shell("am", "force-stop", PACKAGE)
    install_page(0)
    find_row("重试下载")
    d.choose("重试下载")
    proof["completed_labels"] = list(d.wait(title, f"id:queue-state-{int(tag, 16)}-completed",
                                           f"id:queue-progress-{int(tag, 16)}", "100%"))
    assert sql(state) == "7"
    cbz = subprocess.check_output(["adb", "-s", d.serial, "exec-out", "cat", path])
    with ZipFile(io.BytesIO(cbz)) as archive:
        assert archive.namelist() == ["0000.png", "0001.png"]
        assert [archive.read(name) for name in archive.namelist()] == pages
    (out / "restored.cbz").write_bytes(cbz)
    proof.update(cbz_sha256=digest(cbz), page_hashes=[digest(page) for page in pages], destination=path)
    d.screenshot().save(out / "queue-complete.png")


def reader(d, out, proof):
    # The picker opens an actual EPUB on disk. Give the copy a unique filename
    # so the AVD's existing Downloads files are never overwritten.
    name = f"Release-{uuid.uuid4().hex[:9]}.epub"
    path = "/sdcard/Download/" + name
    d.adb("push", str(BOOK), path)
    # adb can preserve the source file's old mtime. Index this test's copy
    # before opening Downloads so it is visible in the system picker.
    d.shell("touch", path)
    d.shell("am", "broadcast", "-a", "android.intent.action.MEDIA_SCANNER_SCAN_FILE", "-d", "file://" + path)
    open_epub(d, name)
    labels = d.wait("打开小说目录")
    page = next(int(m[1]) for text in labels if (m := re.fullmatch(r"目录 · (\d+) / 75", text)))
    target = page + 1 if page < 75 else page - 1
    d.choose("下一页" if target > page else "上一页")
    d.wait(f"目录 · {target} / 75")
    old_pid = d.shell("pidof", PACKAGE)
    open_epub(d, name)
    d.wait(f"目录 · {target} / 75")
    new_pid = d.shell("pidof", PACKAGE)
    assert old_pid.isdigit() and new_pid.isdigit() and old_pid != new_pid
    d.screenshot().save(out / "reopened-epub.png")
    proof.update(
        epub_sha256=digest(BOOK.read_bytes()), restored_epub_page=target, reader_pids=[old_pid, new_pid]
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("apk", type=Path)
    parser.add_argument("sha256", help="independently recorded signed Release APK hash")
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    d = Device(args.serial, PACKAGE)
    if (
        not d.serial.startswith("emulator-")
        or d.shell("getprop", "ro.kernel.qemu") != "1"
        or d.shell("id", "-u") != "0"
    ):
        raise RuntimeError("Use a rooted test emulator")
    assert digest(args.apk.read_bytes()) == args.sha256
    with ZipFile(args.apk) as apk:
        native = apk.read("lib/x86_64/libnsh.so")
        assert b"No fixture response" not in native and b"decode-events.tsv" not in native
    installed = d.shell("pm", "path", PACKAGE)
    assert installed.startswith("package:") and "\n" not in installed
    assert d.shell("sha256sum", installed.removeprefix("package:")).split()[0] == args.sha256
    args.out.mkdir(parents=True, exist_ok=False)
    proof = dict(
        serial=d.serial,
        api=d.shell("getprop", "ro.build.version.sdk"),
        apk_sha256=args.sha256,
        elf_sha256=digest(native),
        passed=False,
    )
    try:
        with blocked_uids(d, [PACKAGE]) as guard:
            proof["test_uid"], proof["first_output_rules"] = guard[PACKAGE]
            queue(d, args.out, proof)
            reader(d, args.out, proof)
        proof["passed"] = True
    finally:
        (args.out / "result.json").write_text(
            json.dumps(proof, indent=2, ensure_ascii=False), encoding="utf8"
        )
    print(d.serial, "guest queue error, cold retry, CBZ bytes, EPUB cold position passed")


if __name__ == "__main__":
    main()
