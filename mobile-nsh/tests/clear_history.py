"""Clear one history category at a time in a new emulator-only application profile."""
import argparse
import subprocess

from chapter_turns import reveal
from export_folder import fresh_profile


def check(device):
    if device.shell("id", "-u") != "0":
        raise RuntimeError("Use a rooted test emulator")
    activity = device.package + "/com.longbridge.nsh.AppActivity"

    def launch():
        device.shell("am", "start", "-S", "-W", "-n", activity)
        device.wait("更多", "导航 · 下载")

    launch()
    device.shell("am", "force-stop", device.package)
    uid = device.shell("stat", "-c", "%u", device.data_root)
    assert uid.isdigit()

    def as_app(args, data=b""):
        return subprocess.run(["adb", "-s", device.serial, "shell", "-T", "su", uid, *args],
                              input=data, stdout=subprocess.PIPE, check=True, timeout=30).stdout

    def sql(query):
        return as_app(["sqlite3", "-bail", device.data_root + "/profile/pixeval.db"],
                      query.encode()).decode().strip()

    tables = ["SearchHistoryEntry", "BrowseHistoryEntry", "DownloadHistoryEntry",
              "SubscriptionDownloadHistoryEntry", "WatchLaterEntry"]

    def counts():
        return [int(sql("SELECT COUNT(*) FROM " + table)) for table in tables]

    assert counts() == [0] * 5
    files = [device.data_root + "/downloads/" + name for name in ("a.png", "b.png")]
    for file in files:
        as_app(["tee", file], file.encode())
    payload = "INSERT INTO ArtworkPayloadEntry(SerializedArtwork) VALUES('{}');"
    sql("BEGIN;" + "INSERT INTO SearchHistoryEntry(Value,Time) VALUES('fixture','2026-01-01');"
        + payload + "INSERT INTO BrowseHistoryEntry(ArtworkPayloadEntryId,WorkKey,Id) VALUES(last_insert_rowid(),'i:1','1');"
        + payload + "INSERT INTO WatchLaterEntry(ArtworkPayloadEntryId,WorkKey,Id) VALUES(last_insert_rowid(),'i:2','2');"
        + payload + f"INSERT INTO DownloadHistoryEntry(ArtworkPayloadEntryId,Destination,State) VALUES(last_insert_rowid(),'{files[0]}',7);"
        + payload + "INSERT INTO SubscriptionDownloadHistoryEntry(ArtworkPayloadEntryId,Destination,State,WorkSubscriptionId,ArtworkId)"
        + f" VALUES(last_insert_rowid(),'{files[1]}',7,12,'2'); COMMIT;")
    launch()
    device.choose("更多")
    device.tap(reveal(device, "导航 · 设置"))
    device.tap(reveal(device, "图片缓存"))
    for label, expected in [
        ("清除搜索历史", [0, 1, 1, 1, 1]),
        ("清除浏览历史", [0, 0, 1, 1, 1]),
        ("清除下载历史", [0, 0, 0, 0, 1]),
    ]:
        before = counts()
        device.tap(reveal(device, label))
        device.choose("取消")
        assert counts() == before
        device.tap(reveal(device, label))
        device.choose("清除")
        reveal(device, "已清除所选历史记录")
        assert counts() == expected
    launch()
    assert counts() == [0, 0, 0, 0, 1]
    for file in files:
        assert as_app(["cat", file]) == file.encode()
    print(device.serial, "cancel, scoped deletion, retained watch-later and both output files passed after restart")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("apk")
    args = parser.parse_args()
    with fresh_profile(args.serial, args.apk, "io.github.pixeval.tests.history") as fixture:
        check(fixture)
