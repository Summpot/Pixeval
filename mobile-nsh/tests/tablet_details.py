"""Exercise the same two saved works in a phone stack and a live tablet split view."""
import argparse
import json
import re
import subprocess
import uuid

from chapter_turns import Device, PACKAGE, reveal
from mixed_flow import ROOT


def check(d):
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1" or d.shell("id", "-u") != "0":
        raise RuntimeError("Use a rooted, isolated emulator with a guest profile")
    activity = PACKAGE + "/com.longbridge.nsh.AppActivity"
    d.shell("am", "start", "-S", "-W", "-n", activity)
    d.wait("更多", "导航 · 下载")
    d.shell("am", "force-stop", PACKAGE)
    uid = d.shell("stat", "-c", "%u", ROOT)
    assert uid.isdigit()

    def sql(statement):
        return subprocess.check_output(["adb", "-s", d.serial, "shell", "-T", "su", uid,
            "sqlite3", "-bail", ROOT + "/profile/pixeval.db"], input=statement.encode()).decode().strip()
    def override(key):
        result = re.search(r"Override [^:]+:\s*(\S+)", d.shell("wm", key))
        return result[1] if result else "reset"

    size, density = override("size"), override("density")
    seed = int(uuid.uuid4().hex[:12], 16)
    ids = [seed, seed + 1]
    titles = [f"Tablet test {i}" for i in ids]
    keys = ",".join(f"'split-test-{i}'" for i in ids)
    assert sql(f"SELECT count(*) FROM WatchLaterEntry WHERE WorkKey IN ({keys});") == "0"
    setup = ["BEGIN IMMEDIATE;"]
    for i, title in zip(ids, titles):
        art = dict(id=i, title=title, type="illust", page_count=1, image_urls={}, create_date="2024-01-01T00:00:00Z",
                   user=dict(id=9, name="Split view fixture", account="fixture"))
        setup += ["INSERT INTO ArtworkPayloadEntry(SerializedArtwork) VALUES('" + json.dumps(art) + "');",
                  "INSERT INTO WatchLaterEntry(ArtworkPayloadEntryId,SerializeKey,WorkKey,Id) VALUES("
                  f"last_insert_rowid(),'Mako.Model.Illustration','split-test-{i}','{i}');"]
    sql("\n".join(setup + ["COMMIT;"]))
    try:
        d.shell("wm", "density", "160")
        for geometry, wide in [("390x844", False), ("1024x768", True)]:
            d.shell("wm", "size", geometry)
            d.shell("am", "start", "-S", "-W", "-n", activity)
            d.choose("更多")
            d.tap(reveal(d, "导航 · 稍后再看"))
            screen = d.wait(*titles)
            if wide:
                screen = d.wait(*titles, "选择作品查看详情")
                assert screen[titles[0]][2] <= screen["选择作品查看详情"][0]
            for i, title in zip(ids, titles):
                d.choose(title)
                label = f"ID · {i}"
                screen = d.wait(label, "登录以查看此条目")
                if wide:
                    assert screen[titles[0]][2] <= screen[label][0], screen
                else:
                    assert title not in screen, screen
                    d.shell("input", "keyevent", "4")
                    d.wait(*titles)
            if wide:
                d.shell("wm", "size", "768x1024")
                screen = d.wait(*titles, label)
                assert screen[titles[0]][2] <= screen[label][0], screen
                d.shell("input", "keyevent", "4")
                d.wait(*titles)
            print(d.serial, geometry, "selected both works and retained the list", flush=True)
    finally:
        d.shell("am", "force-stop", PACKAGE)
        d.shell("wm", "size", size)
        d.shell("wm", "density", density)
        sql(f"BEGIN IMMEDIATE; DELETE FROM ArtworkPayloadEntry WHERE ArtworkPayloadEntryId IN "
            f"(SELECT ArtworkPayloadEntryId FROM WatchLaterEntry WHERE WorkKey IN ({keys})); "
            f"DELETE FROM WatchLaterEntry WHERE WorkKey IN ({keys}); COMMIT;")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
