"""Exercise a delayed, account-bound artwork response across a real Android Activity recreation."""

import argparse
import hashlib
import json
import re
import subprocess
import tempfile
import time
import uuid
from contextlib import ExitStack
from functools import partial
from pathlib import Path
from zipfile import ZipFile

from chapter_turns import Device, reveal, open_discovery
from offline_candidate import PACKAGE
from offline_responses import responses
from offline_social import account, app_file, login_token, recording, without_network
from social_flows import start

ACTIVITY = PACKAGE + "/com.longbridge.nsh.AppActivity"
A = "Fixture Reader · 42"
B = "Fixture Premium · 44"


def wait_until(read, message, seconds=25):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        result = read()
        if result:
            return result
        time.sleep(0.15)
    raise AssertionError(message)


def verified_package(d, reference):
    if (
        not d.serial.startswith("emulator-")
        or d.shell("getprop", "ro.kernel.qemu") != "1"
        or d.shell("id", "-u") != "0"
    ):
        raise RuntimeError("Use a rooted disposable AVD")
    with ZipFile(reference) as contents:
        native = contents.read("lib/x86_64/libnsh.so")
    if not all(
        marker in native
        for marker in (b"No fixture response", b"responses.json", b"gate-events.tsv", b"receiver-dropped")
    ):
        raise RuntimeError("Reference APK lacks the offline transport with a controllable response gate")
    with reference.open("rb") as f:
        expected = hashlib.file_digest(f, "sha256").hexdigest()
    installed = d.shell("pm", "path", PACKAGE)
    if not installed.startswith("package:") or "\n" in installed:
        raise RuntimeError("Expected a standalone installed fixture APK")
    with tempfile.TemporaryDirectory() as tmp:
        copy = Path(tmp) / "installed.apk"
        d.adb("pull", installed.removeprefix("package:"), str(copy))
        with copy.open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != expected:
                raise RuntimeError("Installed fixture differs from the verified reference APK")
    return {"apk_sha256": expected, "elf_sha256": hashlib.sha256(native).hexdigest()}


def gate_status(d, gate, *states):
    lines = app_file(d, "read", "gate-events.tsv").decode().splitlines()
    return next((line.split("\t")[1] for line in lines if line in {f"{gate}\t{s}" for s in states}), None)


def open_work(d, work):
    d.shell("am", "start", "-a", "android.intent.action.VIEW", "-d", f"pixeval://illust/{work}", "-p", PACKAGE)


def read_database(d, owner, sql):
    root = f"{d.data_root}/accounts/{owner}/profile/pixeval.db"
    uid = d.shell("stat", "-c", "%u", d.data_root)
    return (
        subprocess.check_output(
            ["adb", "-s", d.serial, "shell", "-T", "su", uid, "sqlite3", "-bail", root],
            input=("PRAGMA query_only=ON; " + sql).encode(),
        )
        .decode()
        .splitlines()
    )


def detail_record(d, owner, ids):
    sql = (
        "SELECT p.SerializedArtwork FROM BrowseHistoryEntry AS h "
        "JOIN ArtworkPayloadEntry AS p USING(ArtworkPayloadEntryId) WHERE h.Id IN ("
        + ",".join(f"'{int(i)}'" for i in ids)
        + ");"
    )
    rows = read_database(d, owner, sql)
    return {str(item["id"]): item["title"] for item in (json.loads(row) for row in rows if row.strip())}


def instance(d):
    dump = d.shell("dumpsys", "activity", PACKAGE)
    match = re.search(
        r"ACTIVITY " + re.escape(ACTIVITY) + r" (\w+) pid=(\d+).*?Local Activity ([a-f0-9]+) State:",
        dump,
        re.DOTALL,
    )
    if not match or "mResumed=true" not in dump:
        return None
    task = re.search(r"TASK .*?id=(\d+)", dump)
    return {"token": match[1], "pid": match[2], "instance": match[3], "task": task[1] if task else None}


def events(d, pid):
    # App callbacks identify the Activity class and client PID. Server events include its full component.
    tags = [
        prefix + suffix + ":I"
        for prefix in ("am_", "wm_")
        for suffix in (
            "destroy_activity",
            "restart_activity",
            "create_activity",
            "resume_activity",
            "on_destroy_called",
            "on_create_called",
            "on_resume_called",
            "on_stop_called",
        )
    ]
    output = d.adb("logcat", "-b", "events", "-d", "-v", "epoch", *tags, "*:S")
    return [
        line
        for line in output.splitlines()
        if "com.longbridge.nsh.AppActivity" in line
        and (PACKAGE + "/" in line or re.match(r"^\s*[\d.]+\s+" + pid + r"\s", line))
    ]


def recreate(d, proof, cleanup):
    before = instance(d)
    assert before and before["task"], before
    proof["before"] = before
    previous = set(events(d, before["pid"]))
    # Changing View attribute inspection triggers ActivityThread's framework relaunch.
    # API 26 provides the global switch; newer releases support a per-package switch.
    scoped = int(proof["api"]) >= 29
    key = "debug_view_attributes_application_package" if scoped else "debug_view_attributes"
    original = d.shell("settings", "get", "global", key)
    value = PACKAGE if scoped else ("0" if original == "1" else "1")
    if scoped and (original == PACKAGE or d.shell("settings", "get", "global", "debug_view_attributes") == "1"):
        raise RuntimeError("Per-package View inspection is already enabled")
    restore = ("delete", "global", key) if original == "null" else ("put", "global", key, original)
    cleanup.callback(d.shell, "settings", *restore)
    proof["recreation_setting"] = {"key": key, "before": original, "during": value}
    d.shell("settings", "put", "global", key, value)

    def replacement():
        current = instance(d)
        return current if current and current["instance"] != before["instance"] else None

    try:
        after = wait_until(replacement, "Framework did not resume a new Activity instance")
    finally:
        proof["android_events"] = [line for line in events(d, before["pid"]) if line not in previous]
    proof["after"] = after
    assert (
        before["pid"] == after["pid"] and before["task"] == after["task"] and before["token"] == after["token"]
    ), (before, after)
    lifecycle = "\n".join(proof["android_events"])
    if scoped:
        assert "on_destroy_called" in lifecycle and "on_create_called" in lifecycle, lifecycle
    else:
        assert ",destroy]" in lifecycle and "handleRelaunchActivity" in lifecycle, lifecycle
    print(d.serial, "same PID, token and task, new Activity instance", before, after, flush=True)


def home(d):
    for _ in range(5):
        screen = d.screen()
        if "id:home-edit" in screen:
            return
        if screen:
            d.shell("input", "keyevent", "4")
    d.wait("id:home-edit")


def check(d, out, proof):
    nonce = 1000000 + int(uuid.uuid4().hex[:10], 16)
    keep, race = nonce, nonce + 1
    gate_a, gate_b = nonce + 2, nonce + 3
    proof["gates"] = {"old_uid42": gate_a, "new_uid44": gate_b}
    ids = [keep, race]
    routes = responses()
    source = next(r for r in routes if r["name"] == "detail-71")
    base = source["replies"][0][1]["illust"]
    old, fresh, retained = (f"A-late-{race}", f"B-current-{race}", f"A-kept-{keep}")
    for owner, work, title, gate in (
        (42, keep, retained, None),
        (42, race, old, gate_a),
        (44, race, fresh, gate_b),
    ):
        route = dict(
            source,
            name=f"detail-{owner}-{work}",
            query={"illust_id": str(work)},
            bearer="offline-access" if owner == 42 else "offline-premium-access",
            replies=[(200, {"illust": dict(base, id=work, title=title)})],
        )
        if gate is not None:
            route["gate"] = gate
        routes.insert(0, route)
    with recording(d, out / "requests.tsv", routes), ExitStack() as cleanup:
        if int(proof["api"]) == 26:
            key = "debug_view_attributes"
            original = d.shell("settings", "get", "global", key)
            proof["view_inspection_before_setup"] = original
            if original == "null":
                # On Android 8 deleting the row alone may leave the previous core value
                # cached by ActivityManager. Publish its default before starting the app.
                cleanup.callback(d.shell, "settings", "delete", "global", key)
                d.shell("settings", "put", "global", key, "0")
        app_file(d, "write", "gate-events.tsv", b"")
        cleanup.callback(lambda: (out / "gate-events.tsv").write_bytes(app_file(d, "read", "gate-events.tsv")))
        account(d, B, "offline-premium")
        account(d, A, "offline-refresh")
        open_work(d, keep)
        d.wait(retained)
        assert detail_record(d, 42, ids) == {str(keep): retained}
        assert detail_record(d, 44, ids) == {}
        open_work(d, race)
        wait_until(lambda: gate_status(d, gate_a, "waiting"), "UID 42 failed to start its gated request")
        d.wait(f"ID · {race}")
        recreate(d, proof, cleanup)
        home(d)
        d.tap(reveal(d, "账号 · " + A))
        d.tap(reveal(d, B))
        reveal(d, "账号 · " + B)
        open_work(d, race)
        wait_until(lambda: gate_status(d, gate_b, "waiting"), "UID 44 did not request the same work")
        assert not gate_status(d, gate_a, "timeout", "receiver-dropped", "delivered")
        app_file(d, "write", f"release-{gate_b}", b"yes")
        wait_until(lambda: gate_status(d, gate_b, "delivered"), "UID 44 response was not delivered")
        d.wait(fresh, f"ID · {race}")
        proof["b_before_release"] = detail_record(d, 44, ids)
        assert proof["b_before_release"] == {str(race): fresh}
        app_file(d, "write", f"release-{gate_a}", b"yes")
        proof["old_reply"] = wait_until(
            lambda: gate_status(d, gate_a, "receiver-dropped", "delivered"),
            "UID 42 producer did not attempt its late reply",
        )
        assert old not in d.wait(fresh, f"ID · {race}")
        assert d.shell("pidof", PACKAGE) == proof["before"]["pid"]
        d.screenshot().save(out / "detail-after-late-reply.png")
        # Check persisted state after a real cold restart, separately from the same-process recreation above.
        start(d)
        reveal(d, "账号 · " + B)
        d.choose("更多")
        d.tap(reveal(d, "导航 · 浏览历史"))
        screen = d.wait(fresh)
        assert old not in screen and retained not in screen
        d.screenshot().save(out / "history-after-restart.png")
        proof["a_after_restart"] = detail_record(d, 42, ids)
        proof["b_after_restart"] = detail_record(d, 44, ids)
        assert proof["a_after_restart"] == {str(keep): retained}
        assert proof["b_after_restart"] == {str(race): fresh}
        proof["stale_payloads_in_b"] = int(
            read_database(
                d,
                44,
                f"SELECT count(*) FROM ArtworkPayloadEntry WHERE instr(SerializedArtwork, 'A-late-{int(race)}') > 0;",
            )[0]
        )
        assert proof["stale_payloads_in_b"] == 0
        proof["work_ids"] = ids
        print(
            d.serial,
            "late A reply:",
            proof["old_reply"],
            "B's detail and restarted history remained isolated",
            flush=True,
        )


def check_feed_changes(d, out, proof):
    routes = responses()
    gate = int(uuid.uuid4().hex[:10], 16)
    cases = (
        ("following", "关注新作", "关注可见性", "私密关注", {"restrict": "private"}, 131),
        ("rank", "排行榜", "榜单模式 · ", "周榜", {"mode": "week"}, 111),
    )
    for index, (source, _, _, _, query, first_id) in enumerate(cases):
        first = next(route for route in routes if route["name"] == source)
        second = next(route for route in routes if route["name"] == source + "-next")
        first["query"] = {"restrict": "public"} if source == "following" else {"mode": "day"}
        first_page = first["replies"][0][1]
        old_card = first_page["illusts"][0]
        new_card = dict(old_card, id=first_id + 10_000, title=f"{source} current")
        late_card = dict(old_card, id=first_id + 1, title=f"{source} obsolete")
        second.update(gate=gate + index, replies=[(200, {"illusts": [late_card]})])
        routes.insert(
            0, dict(first, name=source + "-changed", query=query, replies=[(200, {"illusts": [new_card]})])
        )
    with recording(d, out / "requests.tsv", routes), ExitStack() as cleanup:
        app_file(d, "write", "gate-events.tsv", b"")
        cleanup.callback(lambda: (out / "gate-events.tsv").write_bytes(app_file(d, "read", "gate-events.tsv")))
        account(d, A, "offline-refresh")
        open_discovery(d)
        for index, (source, source_label, menu, selection, _, first_id) in enumerate(cases):
            d.choose("作品来源")
            d.choose(source_label)
            if source == "rank":
                selector = next(key for key in d.screen() if key.startswith(menu))
                if selector != menu + "日榜":
                    d.choose(selector)
                    d.choose("日榜")
            first_card = f"Fixture work {first_id}"
            d.wait(first_card)
            d.tap(reveal(d, "下一页"))
            pending = gate + index
            wait_until(partial(gate_status, d, pending, "waiting"), source + " did not begin loading page two")
            selector = next(key for key in d.screen() if key.startswith(menu))
            d.choose(selector)
            d.choose(selection)
            current, obsolete = source + " current", source + " obsolete"
            screen = d.wait(current)
            assert first_card not in screen and obsolete not in screen
            assert not gate_status(d, pending, "delivered", "receiver-dropped", "timeout")
            app_file(d, "write", f"release-{pending}", b"yes")
            outcome = wait_until(
                partial(gate_status, d, pending, "delivered", "receiver-dropped"), source + " did not release"
            )
            screen = d.wait(current)
            assert first_card not in screen and obsolete not in screen
            d.screenshot().save(out / f"{source}-after-late-page.png")
            proof[source] = {"gate": pending, "old_page": outcome, "visible": current}
            print(d.serial, source, "changed before old page release:", outcome, flush=True)


def check_expiry(d, out, proof):
    routes = responses()
    setting = next(r for r in routes if r["name"] == "ai-setting")
    denied = (401, {"error": {"message": "Synthetic expired session"}})
    setting.update(bearer="offline-access", replies=[denied])
    original = next(r for r in routes if r["name"] == "synthetic-login")
    token = dict(original["replies"][0][1], access_token="offline-restored-access")
    routes[:0] = [
        dict(
            original,
            name="relogin-42",
            form={"refresh_token": "offline-renew"},
            replies=[(200, dict(token, refresh_token="offline-renewed"))],
        ),
        dict(
            original,
            name="refresh-recovered",
            form={"refresh_token": "offline-renewed"},
            replies=[(200, token)],
        ),
        dict(
            setting,
            name="recovered-preference",
            bearer="offline-restored-access",
            replies=[(200, {"show_ai": True})],
        ),
    ]
    with recording(d, out / "requests.tsv", routes):
        start(d)
        d.tap(reveal(d, *["账号 · " + label for label in (A, B, "本地访客")]))
        login_token(d, "offline-refresh")
        d.tap(reveal(d, "账号 · " + A))
        d.tap(reveal(d, "查看 AI 作品显示设置"))
        reveal(d, "登录已失效，请重新登录")
        reveal(d, "使用 Refresh Token 登录")
        start(d)
        d.tap(reveal(d, "账号 · 本地访客"))
        reveal(d, "当前资料 · 本地访客")
        login_token(d, "offline-renew")
        d.tap(reveal(d, "账号 · " + A))
        d.tap(reveal(d, "查看 AI 作品显示设置"))
        d.wait("Pixiv 账号 · 显示 AI 作品")
    rows = [row.split("\t")[2:] for row in (out / "requests.tsv").read_text().splitlines()]
    relevant = [
        row
        for row in rows
        if row[0]
        in {"ai-setting", "synthetic-login", "relogin-42", "refresh-recovered", "recovered-preference"}
    ]
    first = relevant.index(["ai-setting", "401"])
    proof["authentication_sequence"] = relevant[first:]
    assert relevant[first:] == [
        ["ai-setting", "401"],
        ["synthetic-login", "200"],
        ["ai-setting", "401"],
        ["relogin-42", "200"],
        ["refresh-recovered", "200"],
        ["recovered-preference", "200"],
    ], relevant
    print(d.serial, "expired session offered login, cold-started as guest and recovered UID 42", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("reference", type=Path)
    parser.add_argument("output", type=Path)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--feed-changes", dest="scenario", action="store_const", const=check_feed_changes)
    modes.add_argument("--expired", dest="scenario", action="store_const", const=check_expiry)
    parser.set_defaults(scenario=check)
    args = parser.parse_args()
    d = Device(args.serial, PACKAGE)
    proof = verified_package(d, args.reference)
    args.output.mkdir(parents=True, exist_ok=False)
    proof.update(serial=d.serial, api=d.shell("getprop", "ro.build.version.sdk"), passed=False)
    try:
        with without_network(d) as (uid, rules):
            proof.update(test_uid=uid, first_output_rules=rules)
            args.scenario(d, args.output, proof)
        proof["passed"] = True
    finally:
        (args.output / "result.json").write_text(json.dumps(proof, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
