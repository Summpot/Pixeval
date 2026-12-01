"""Verify single-file deletion from a restored queue on an isolated userdebug Android emulator."""
import argparse
from output_settings import set_overwrite
import base64
import hashlib
import json
import subprocess
import time
import uuid
from pathlib import Path
from urllib.parse import quote, unquote
import xml.etree.ElementTree as ET
from chapter_turns import Device, reveal, open_downloads
from navigation_shell import bounds, snapshot


def check_queue_filters(device, evidence, task_id):
    """Reach the rightmost chips with real horizontal gestures, then restore the task."""
    def choose_filter(state, forward):
        name = "queue-filter-" + state
        for _ in range(6):
            screen = device.wait("id:queue-filter")
            strip = screen["id:queue-filter"]
            item = screen.get("id:" + name)
            # UIAutomator clips children at the scrolling viewport. A chip at
            # an edge can also be moving after a fling. Use its entire bounds.
            if item and item[0] > strip[0] and item[2] < strip[2]:
                nodes, _ = snapshot(device, evidence, "filter-" + state + "-before", ids=[name])
                device.tap(bounds(nodes[name]))
                snapshot(device, evidence, "filter-" + state + "-after", ids=[name])
                return
            x1, y1, x2, y2 = strip
            start, end = (0.82, 0.18) if forward else (0.18, 0.82)
            device.shell("input", "swipe", str(round(x1+(x2-x1)*start)), str((y1+y2)//2),
                         str(round(x1+(x2-x1)*end)), str((y1+y2)//2), "330")
        raise AssertionError(f"Cannot reach status {state!r} in {strip}")

    for state in ("paused", "queued", "pending"):
        choose_filter(state, True)
        screen = device.wait("没有符合条件的下载任务")
        assert "id:queue-task-" + task_id not in screen
        chip = "queue-filter-" + state
        nodes, _ = snapshot(device, evidence, "filtered-" + state, ids=[chip], text="没有符合条件的下载任务")
        assert nodes[chip].get("selected") == "true", nodes[chip].attrib
    # Enter and leave selection while this filtered result has zero rows.
    device.choose("id:queue-multi")
    device.choose("id:queue-multi")
    choose_filter("completed", False)
    device.wait("id:queue-task-" + task_id)


def check(device, export_tree=None, automatic_root=None, evidence=None):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1" or device.shell("id", "-u") != "0":
        raise RuntimeError("An isolated, rooted userdebug emulator is required")
    activity = device.package + "/com.longbridge.nsh.AppActivity"
    device.shell("am", "start", "-S", "-W", "-n", activity)
    device.wait("更多", "导航 · 下载")
    device.shell("am", "force-stop", device.package)
    uid = device.shell("stat", "-c", "%u", device.data_root)
    assert uid.isdigit()
    def as_app(args, data=b""):
        return subprocess.run(["adb", "-s", device.serial, "shell", "-T", "su", uid, *args],
                              input=data, stdout=subprocess.PIPE, check=True, timeout=40).stdout
    def sql(query):
        return as_app(["sqlite3", "-bail", device.data_root + "/profile/pixeval.db"], query.encode()).decode().strip()
    token = uuid.uuid4().hex[:12]
    title = "Queue-" + token
    artwork_id = str(int(token, 16))
    if evidence is not None:
        evidence.mkdir(parents=True, exist_ok=True)
    folder = device.data_root + "/downloads/" + title
    file = folder + "/fixture.png"
    sibling = folder + "/keep.txt"
    published = automatic_root + "/" + title + "/fixture.png" if automatic_root else None
    assert sql(f"SELECT count(*) FROM DownloadHistoryEntry WHERE Destination='{file}';") == "0"
    more = "《" + title + "》的更多操作"
    def set_policy(replace):
        device.shell("am", "start", "-S", "-W", "-n", activity)
        device.choose("更多")
        device.tap(reveal(device, "导航 · 设置"))
        device.tap(reveal(device, "下载设置"))
        return set_overwrite(device, replace)

    def simulate_interruption(root, display):
        # Interrupt the replacement after the original moved aside. Seed only
        # this test's transaction in the real provider and its private journal.
        device.shell("am", "force-stop", device.package)
        prefs = "/data/user/0/" + device.package + "/shared_prefs/"
        grants = ET.fromstring(as_app(["cat", prefs + "pixeval-export-trees.xml"]))
        values = {item.get("name"): item.text for item in grants}
        profile = next(key[:-5] for key, name in values.items() if key.endswith("-name") and name == display)
        tree = values[profile]
        assert tree.startswith("content://com.android.externalstorage.documents/tree/")
        subdir = root + "/" + title + "/"
        stage, backup = "pixeval-stage-" + token + ".png", "pixeval-previous-" + token + ".png"
        device.shell("mv", subdir + "fixture.png", subdir + backup)
        device.shell("touch", subdir + stage)
        journal = prefs + "pixeval-tree-recovery.xml"
        exists = device.shell("sh", "-c", f"'test -f {journal} && echo yes || echo no'")
        state = ET.fromstring(as_app(["cat", journal])) if exists == "yes" else ET.Element("map")
        directory = unquote(tree.split("/tree/", 1)[1]) + "/" + title
        prefix = tree + "/document/" + quote(directory, safe="") + "/fixture.png/"
        assert not any(item.get("name", "").startswith(prefix) for item in state)
        checksum = base64.b64encode(hashlib.sha256(b"selected fixture").digest()).decode()
        for field, value in (("stage", stage), ("backup", backup), ("digest", checksum)):
            ET.SubElement(state, "string", name=prefix + field).text = value
        as_app(["tee", journal], ET.tostring(state, encoding="utf-8", xml_declaration=True))
        device.shell("restorecon", journal)

    def open_file():
        device.shell("am", "start", "-S", "-W", "-n", activity)
        open_downloads(device)
        device.choose("普通下载")
        device.choose("搜索标题或作品 ID")
        device.shell("input", "text", title)
        device.shell("input", "keyevent", "4")
        # The keyboard inset animates the list after Back on Android 8. Wait for
        # the row to keep the same bounds across two accessibility snapshots.
        end = time.monotonic() + 30
        bounds = None
        while time.monotonic() < end:
            current = device.screen().get(more)
            if current and current == bounds:
                break
            bounds = current
        if evidence is not None:
            progress_id = "queue-progress-" + artwork_id
            state_id = f"queue-state-{artwork_id}-completed"
            controls, _ = snapshot(device, evidence, "completed-task",
                                   ids=["queue-search", "queue-multi", "queue-settings", state_id, progress_id], text=title)
            assert "100%" in controls[progress_id].get("content-desc", "")
            check_queue_filters(device, evidence, artwork_id)
            device.choose("id:queue-multi")
            device.choose("id:queue-select-" + artwork_id)
            device.wait("已选 1 项")
            snapshot(device, evidence, "selected-task", ids=["queue-select-" + artwork_id], text="已选 1 项")
            device.choose("id:queue-multi")
        device.tap(reveal(device, more))
        device.choose("查看下载文件")
        output_id = "queue-output-" + artwork_id + "-0"
        device.tap(reveal(device, "id:" + output_id))
        if evidence is not None:
            relative = title + "/fixture.png"
            files, _ = snapshot(device, evidence, "output-file", ids=[output_id], text=relative)
            assert files[output_id].get("content-desc") == relative
            assert files[output_id].get("selected") == "true"
        reveal(device, "删除所选文件")
    previous_policy = None
    try:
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
        open_file()
        if published:
            deadline = time.monotonic() + 30
            while time.monotonic() < deadline:
                if device.shell("sh", "-c", "'test -f " + published + " && echo yes || echo no'") == "yes":
                    break
                time.sleep(.25)
            assert device.shell("cat", published) == "selected fixture"
        if export_tree:
            root, display = export_tree
            relative = title + "/fixture.png"
            previous_policy = set_policy(False)
            open_file()
            device.choose("存到授权目录")
            device.wait("已保存到 " + display + " · " + relative)
            dest = root + "/" + relative
            assert device.shell("cat", dest) == "selected fixture"
            # Change the source so a skip cannot pass by rewriting identical bytes.
            as_app(["tee", file], b"replacement fixture")
            simulate_interruption(root, display)
            open_file()
            device.choose("存到授权目录")
            device.wait("已保留同名文件 · " + relative)
            assert device.shell("cat", dest) == "selected fixture"
            assert device.shell("ls", "-1", root + "/" + title) == "fixture.png"
            set_policy(True)
            open_file()
            device.choose("存到授权目录")
            device.wait("已保存到 " + display + " · " + relative)
            assert device.shell("cat", dest) == "replacement fixture"
            assert device.shell("ls", "-1", root + "/" + title) == "fixture.png"
            assert device.shell("sh", "-c", "'test ! -e " + root + "/fixture.png && echo nested'") == "nested"
            device.shell("rm", "-f", dest)
            device.shell("rmdir", root + "/" + title)
            as_app(["tee", file], b"selected fixture")
            print(device.serial, "recovered interrupted replacement, retained prior bytes, then overwrote only the selected file", flush=True)
        device.tap(reveal(device, "删除所选文件"))
        device.choose("保留文件")
        assert as_app(["cat", file]) == b"selected fixture"
        device.tap(reveal(device, "删除所选文件"))
        device.choose("删除文件")
        device.wait("此任务没有可用的本地文件")
        assert as_app(["cat", sibling]) == b"unrelated fixture"
        if published:
            assert device.shell("cat", published) == "selected fixture"
            print(device.serial, "ordinary completed output auto-saved and public copy survived private deletion", flush=True)
        assert as_app(["ls", "-1", folder]).decode().splitlines() == ["keep.txt"]
        assert sql(f"SELECT count(*) FROM DownloadHistoryEntry WHERE Destination='{file}';") == "1"
        device.tap(reveal(device, more))
        device.choose("查看原作品")
        device.wait("登录以查看此条目")
        print(device.serial, "cancel retained chosen output; confirmation removed only it; history, sibling and source link verified")
    finally:
        device.shell("am", "force-stop", device.package)
        sql(f"BEGIN IMMEDIATE; DELETE FROM ArtworkPayloadEntry WHERE ArtworkPayloadEntryId IN "
            f"(SELECT ArtworkPayloadEntryId FROM DownloadHistoryEntry WHERE Destination='{file}'); "
            f"DELETE FROM DownloadHistoryEntry WHERE Destination='{file}'; COMMIT;")
        as_app(["rm", "-f", file, sibling])
        as_app(["rmdir", folder])
        if published:
            device.shell("rm", "-f", published)
            device.shell("sh", "-c", "'test ! -d " + automatic_root + "/" + title + " || rmdir " + automatic_root + "/" + title + "'")
        if previous_policy is not None:
            set_policy(previous_policy)


if __name__ == "__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("--evidence", type=Path, help="save the actual task, selection and output screenshots and accessibility trees")
    args = parser.parse_args()
    check(Device(args.serial), evidence=args.evidence)
