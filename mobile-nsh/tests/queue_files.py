"""Verify single-file deletion from a restored queue on an isolated userdebug Android emulator."""
import argparse
import json
import subprocess
import time
import uuid
from chapter_turns import Device, PACKAGE
from mixed_flow import ROOT


def check(device):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1" or device.shell("id", "-u") != "0":
        raise RuntimeError("An isolated, rooted userdebug emulator is required")
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"
    device.shell("am", "start", "-S", "-W", "-n", activity)
    device.wait("普通下载")
    device.shell("am", "force-stop", PACKAGE)
    uid = device.shell("stat", "-c", "%u", ROOT)
    assert uid.isdigit()
    def as_app(args, data=b""):
        return subprocess.run(["adb", "-s", device.serial, "shell", "-T", "su", uid, *args],
                              input=data, stdout=subprocess.PIPE, check=True, timeout=40).stdout
    def sql(query):
        return as_app(["sqlite3", "-bail", ROOT + "/profile/pixeval.db"], query.encode()).decode().strip()
    token = uuid.uuid4().hex[:12]
    title = "Queue-" + token
    folder = ROOT + "/downloads/" + title
    file = folder + "/fixture.png"
    sibling = folder + "/keep.txt"
    as_app(["mkdir", folder])
    as_app(["tee", file], b"selected fixture")
    as_app(["tee", sibling], b"unrelated fixture")
    device.shell("restorecon", "-RF", folder)
    entry = json.dumps(dict(id=int(token,16), title=title, type="illust", image_urls={}, page_count=1,
                  user=dict(id=9,name="Fixture",account="fixture"), create_date="2024-01-01T00:00:00Z",
                  meta_single_page=dict(original_image_url="https://example.invalid/fixture.png")))
    sql("BEGIN IMMEDIATE; INSERT INTO ArtworkPayloadEntry(SerializedArtwork) VALUES('" + entry + "');"
        "INSERT INTO DownloadHistoryEntry(ArtworkPayloadEntryId,SerializeKey,Destination,State,FormatToken) "
        f"VALUES(last_insert_rowid(),'Mako.Model.Illustration','{file}',7,'Original'); COMMIT;")
    device.shell("am", "start", "-W", "-n", activity)
    device.choose("普通下载")
    device.choose("搜索标题或作品 ID")
    device.shell("input", "text", title)
    device.shell("input", "keyevent", "4")
    more = "《" + title + "》的更多操作"
    # The keyboard inset animates the list after Back on Android 8. Wait for
    # the row to keep the same bounds across two accessibility snapshots.
    end = time.monotonic() + 30
    bounds = None
    while time.monotonic() < end:
        current = device.screen().get(more)
        if current and current == bounds:
            break
        bounds = current
    device.choose(more)
    device.choose("查看下载文件")
    device.wait("另存到文件", "删除所选文件")
    device.choose("删除所选文件")
    device.choose("保留文件")
    assert as_app(["cat", file]) == b"selected fixture"
    device.choose("删除所选文件")
    device.choose("删除文件")
    device.wait("此任务没有可用的本地文件")
    assert as_app(["cat", sibling]) == b"unrelated fixture"
    assert as_app(["ls", "-1", folder]).decode().splitlines() == ["keep.txt"]
    assert sql(f"SELECT count(*) FROM DownloadHistoryEntry WHERE Destination='{file}';") == "1"
    device.choose(more)
    device.choose("查看原作品")
    device.wait("登录以查看此条目")
    print(device.serial, "cancel retained chosen output; confirmation removed only it; history, sibling and source link verified")


if __name__ == "__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
