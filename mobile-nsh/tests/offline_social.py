"""Run the complete mobile UI against local responses in the dedicated offline fixture APK."""

import argparse
import io
import json
import re
import subprocess
import tempfile
import time
import uuid
import xml.etree.ElementTree as ET
from contextlib import ExitStack, contextmanager
from functools import partial
from pathlib import Path
from zipfile import ZipFile

from chapter_turns import Device, PACKAGE as PRODUCT_PACKAGE, navigation_alias, open_discovery, open_downloads, open_search, reveal
from image_search import check as pick_image
from offline_candidate import PACKAGE, UI_PACKAGE
from offline_responses import responses
from PIL import Image
from social_flows import start, type_in


DEFERRED_READER = "io.github.pixeval.tests.pendingreader"


@contextmanager
def blocked_fixtures(d, packages):
    if d.package != PACKAGE or not packages or not set(packages) <= {PACKAGE, DEFERRED_READER}:
        raise RuntimeError("Only dedicated Android fixtures may use this guard")
    with blocked_uids(d, packages) as guards:
        yield guards


def rule_present(d, command, rule):
    try:
        d.shell(command, "-w", "5", "-C", *rule)
        return True
    except subprocess.CalledProcessError as error:
        message = (error.stderr or "").lower()
        if error.returncode == 1 and not message:
            expected = "-A " + " ".join(rule)
            listed = d.shell(command, "-w", "5", "-S", "OUTPUT")
            return any(line == expected or line.startswith(expected + " --reject-with ") for line in listed.splitlines())
        if error.returncode == 1 and any(marker in message for marker in (
            "bad rule", "does a matching rule exist", "no chain/target/match by that name",
        )):
            return False
        raise


def set_owned_rule(d, command, rule, present):
    action = "-I" if present else "-D"
    for attempt in range(2):
        if rule_present(d, command, rule) == present:
            return
        try:
            d.shell(command, "-w", "5", action, *rule)
        except (subprocess.CalledProcessError, subprocess.TimeoutExpired):
            # The reply may be missing after Android applied the change.
            if rule_present(d, command, rule) == present:
                return
            if attempt:
                raise
        else:
            if rule_present(d, command, rule) == present:
                return
    raise RuntimeError(f"Could not verify {command} {action} for {rule}")


@contextmanager
def blocked_uids(d, packages):
    if d.package not in packages or not (
        (d.package == PACKAGE and set(packages) <= {PACKAGE, DEFERRED_READER})
        or (d.package == PRODUCT_PACKAGE and packages == [PRODUCT_PACKAGE])
    ):
        raise RuntimeError("Unexpected packages for the Android acceptance guard")
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use a dedicated Android test emulator")
    uids = {p: d.shell("stat", "-c", "%u", "/data/user/0/" + p) for p in packages}
    if len(set(uids.values())) != len(packages) or any(
        not uid.isdecimal() or int(uid) < 10000 for uid in uids.values()
    ):
        raise RuntimeError("Missing or shared Android fixture UID")
    checked = {p: {} for p in packages}
    with ExitStack() as cleanup:
        for command in ("iptables", "ip6tables"):
            for uid in uids.values():
                rule = ("OUTPUT", "-m", "owner", "--uid-owner", uid, "-j", "REJECT")
                if not rule_present(d, command, rule):
                    # A nested scope can inherit an existing rule. Only the
                    # original owner registers cleanup, before the first write.
                    cleanup.callback(set_owned_rule, d, command, rule, False)
                    set_owned_rule(d, command, rule, True)
            top = [
                line
                for line in d.shell(command, "-w", "5", "-S", "OUTPUT").splitlines()
                if line.startswith("-A OUTPUT ")
            ][: len(uids)]
            for package, uid in uids.items():
                expected = rf"-A OUTPUT -m owner --uid-owner {uid} -j REJECT(?: --reject-with [\w-]+)?"
                match = next((line for line in top if re.fullmatch(expected, line)), None)
                if not match:
                    raise RuntimeError(f"{command} must reject every fixture UID before all other rules")
                checked[package][command] = match
        for package in packages:
            d.shell("am", "force-stop", package)
            cleanup.callback(d.shell, "am", "force-stop", package)
        yield {p: (uids[p], checked[p]) for p in packages}


@contextmanager
def without_network(d):
    with blocked_fixtures(d, [PACKAGE]) as guard:
        yield guard[PACKAGE]


def app_file(d, mode, filename, data=None):
    if d.package != PACKAGE or not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_.-]*", filename):
        raise ValueError("Expected an owned offline fixture file")
    root = f"/data/user/0/{PACKAGE}"
    uid = d.shell("stat", "-c", "%u", root)
    if not uid.isdigit() or int(uid) < 10000:
        raise RuntimeError("Install the dedicated fixture APK first")
    cmd = ["adb", "-s", d.serial, "shell", "-T", "su", uid]
    if mode == "write":
        folder = root + "/files"
        path = folder + "/" + filename
        subprocess.run(cmd + ["mkdir", "-p", folder], check=True)
        subprocess.run(cmd + ["tee", path], input=data, stdout=subprocess.DEVNULL, check=True)
        d.shell("chmod", "771", folder)
        d.shell("chmod", "600", path)
        # A root adb shell changing UID still creates files in its own SELinux context.
        for attempt in range(3):
            try:
                d.shell("restorecon", "-F", folder, path)
                break
            except (subprocess.CalledProcessError, subprocess.TimeoutExpired):
                if attempt == 2:
                    raise
                time.sleep(1 + attempt)
    else:
        return subprocess.check_output(cmd + ["cat", root + "/files/" + filename])


@contextmanager
def recording(d, trace, routes=None):
    app_file(d, "write", "responses.json", json.dumps(routes if routes is not None else responses()).encode())
    app_file(d, "write", "requests.tsv", b"")
    try:
        yield
    except Exception:
        # Capture the actual failing view while the fixed package still owns the foreground.
        try:
            from settings_acceptance import capture_final_screen
            folder = trace.parent / "failure-foreground"
            folder.mkdir(exist_ok=True, parents=True)
            problems = capture_final_screen(d, folder)
            if problems:
                print(d.serial, "Could not capture all foreground evidence:", problems, flush=True)
        except Exception as evidence_error:
            print(d.serial, "Foreground capture failed:", evidence_error, flush=True)
        try:
            trace.write_bytes(app_file(d, "read", "requests.tsv"))
        except Exception as trace_error:
            print(d.serial, "Request trace read failed:", trace_error, flush=True)
        raise
    else:
        trace.write_bytes(app_file(d, "read", "requests.tsv"))


def account(d, name, key):
    start(d)
    switch_from_home(d, name, key)


def switch_from_home(d, name, key):
    d.wait("id:home-account")
    labels = ["本地访客", "Fixture Reader · 42", "Fixture Premium · 44"]
    d.tap(reveal(d, *["账号 · " + label for label in labels]))
    reveal(d, *["当前资料 · " + label for label in labels])
    screen = d.screen()
    if "当前资料 · " + name in screen:
        d.shell("input", "keyevent", "4")
    elif name in screen:
        d.choose(name)
    else:
        login_token(d, key)
    reveal(d, "账号 · " + name)


def login_token(d, key):
    reveal(d, "Refresh Token")
    type_in(d, "Refresh Token", key)
    # A closing IME moves the account form. Require a stable button before tapping.
    label = "使用 Refresh Token 登录"
    previous = reveal(d, label)
    for _ in range(5):
        current = d.wait(label)[label]
        if current == previous:
            break
        previous = current
    before = app_file(d, "read", "requests.tsv").count(b"POST\t/auth/token")
    d.tap(current)
    # Android 8 may consume the first touch to finish dismissing the keyboard.
    # Retry only when the filled form is still present and no login was submitted.
    for _ in range(3):
        form = d.screen()
        if "id:home-account" in form or label not in form:
            break
    if (
        label in form
        and any("••" in text for text in form)
        and (app_file(d, "read", "requests.tsv").count(b"POST\t/auth/token") == before)
    ):
        d.tap(form[label])
    d.wait("id:home-account")


def check(d, trace):
    if d.package != PACKAGE or not d.serial.startswith("emulator-") or d.shell("id", "-u") != "0":
        raise RuntimeError("Use the dedicated offline fixture on a rooted test AVD")
    d.shell("am", "force-stop", PACKAGE)
    with recording(d, trace):
        account(d, "Fixture Reader · 42", "offline-refresh")
        open_discovery(d)
        d.wait("Fixture work 71")
        # The one-item first page fits the viewport, so its end is already visible.
        d.wait("当前账号无权查看此内容", "Fixture work 71")
        d.choose("id:discover-retry")
        d.wait("Fixture work 71", "Fixture work 72")
        if b"recommend-next\t403" not in app_file(d, "read", "requests.tsv"):
            raise AssertionError("The offline transport did not handle the feed request")
        print(d.serial, "source retained page one after 403 and appended work 72 after retry", flush=True)
        d.choose("Fixture work 71")
        d.wait("ID · 71")
        d.tap(reveal(d, "作者 · Fixture Artist"))
        d.wait("ID · 43", "Fixture Artist")
        d.tap(reveal(d, "展开简介"))
        d.choose("收起简介")
        print(d.serial, "opened linked artist 43 and expanded and collapsed the biography", flush=True)
        d.shell("input", "keyevent", "4")
        reveal(d, "ID · 71")
        d.tap(reveal(d, "加入稍后再看"))
        d.tap(reveal(d, "从稍后再看移除"))
        print(d.serial, "saved work 71 and removed it from watch later", flush=True)
        d.tap(reveal(d, "作品评论"))
        d.wait("Public thread")
        d.choose("查看回复")
        d.wait("First reply")
        d.choose("更多评论")
        d.wait("Final reply")
        print(d.serial, "opened a thread and loaded its second reply page", flush=True)
        d.shell("input", "keyevent", "4")
        d.wait("Public thread")
        d.choose("更多评论")
        d.wait("Own comment")
        d.choose("删除我的评论")
        d.choose("保留评论")
        d.wait("Own comment")
        d.choose("删除我的评论")
        d.choose("确认删除评论")
        d.wait("Own comment")
        # Wait for the failed request and the dismissal of the confirmation sheet.
        d.wait("尚未确认删除，请刷新核对 · 当前账号无权查看此内容")
        d.choose("删除我的评论")
        d.choose("确认删除评论")
        for _ in range(12):
            screen = d.screen()
            if "Public thread" in screen and "Own comment" not in screen:
                break
        else:
            raise AssertionError("Acknowledged deletion retained the row")
    lines = [line.split("\t") for line in trace.read_text().splitlines() if line.strip()]
    for label, statuses in {
        "recommend-next": ["403", "200"],
        "root-next": ["200"],
        "reply-next": ["200"],
        "delete-own": ["403", "200"],
    }.items():
        assert [line[3] for line in lines if line[2] == label] == statuses, (label, lines)
    print(
        d.serial,
        "offline app: feed retry, both cards, artist biography, save/remove later, paginated replies, cancel/denied/successful comment deletion passed",
    )


def check_navigation(d, trace):
    with recording(d, trace):
        account(d, "Fixture Reader · 42", "offline-refresh")
        open_search(d)
        d.choose("id:search-kind-user")
        type_in(d, "关键词或 ID", "sea")
        d.choose("搜索关键词")
        first_page = d.wait("Search artist 00")
        assert "Fixture Artist" not in first_page
        reveal(d, "Fixture Artist")
        anchored = d.screen()
        assert "Search artist 00" not in anchored
        d.tap(anchored["Fixture Artist"])
        d.wait("ID · 43")
        d.tap(reveal(d, "id:collection-manga"))
        d.choose("Fixture manga 73")
        d.wait("ID · 73", "Fixture manga 73")
        for labels in (
            ("投稿漫画", "Fixture manga 73"),
            ("ID · 43",),
            ("sea", "Fixture Artist"),
            ("sea", "id:search-kind-user"),
        ):
            d.shell("input", "keyevent", "4")
            screen = d.wait(*labels)
            if "Fixture Artist" in labels:
                assert "Search artist 00" not in screen
                assert screen["Fixture Artist"] == anchored["Fixture Artist"], (anchored, screen)
    log = trace.read_bytes()
    assert all(
        route + b"\t200" in log for route in (b"user-search", b"artist", b"posted-manga", b"manga-detail")
    )
    print(
        d.serial,
        "offline navigation: user search → artist → submitted manga → detail; Back retained the result, query and type",
    )


def check_tablet(d, trace):
    def override(setting):
        value = re.search(r"Override [^:]+:\s*(\S+)", d.shell("wm", setting))
        return value[1] if value else "reset"

    with recording(d, trace), ExitStack() as restore:
        account(d, "Fixture Reader · 42", "offline-refresh")
        for setting, dimension in (("density", "160"), ("size", "1180x820")):
            restore.callback(d.shell, "wm", setting, override(setting))
            d.shell("wm", setting, dimension)
        start(d)
        open_discovery(d)
        d.wait("Fixture work 71", "选择作品查看详情")
        d.wait("当前账号无权查看此内容", "Fixture work 71")
        d.choose("id:discover-retry")
        d.wait("Fixture work 72")
        for work_id in (71, 72):
            d.choose(f"Fixture work {work_id}")
            detail = f"ID · {work_id}"
            screen = d.wait(detail, "Fixture work 71", "Fixture work 72")
            assert screen["Fixture work 71"][2] <= screen[detail][0]
        d.tap(reveal(d, "作者 · Fixture Artist"))
        d.wait("ID · 43", "Fixture Artist")
        d.shell("input", "keyevent", "4")
        screen = d.wait("ID · 72", "Fixture work 71", "Fixture work 72")
        assert screen["Fixture work 71"][2] <= screen["ID · 72"][0]
        d.shell("input", "keyevent", "4")
        d.wait("选择作品查看详情", "Fixture work 71", "Fixture work 72")
    print(
        d.serial,
        "1180x820 authenticated split view: selected works 71 and 72, visited artist 43, returned to work 72 and kept both list items",
    )


def check_resume(d, trace):
    with recording(d, trace):
        account(d, "Fixture Reader · 42", "offline-refresh")
        d.tap(reveal(d, "账号 · Fixture Reader · 42"))
        d.tap(reveal(d, "使用本地访客资料"))
        reveal(d, "账号 · 本地访客")
        # A duplicate is delivered to the existing activity without starting a new window.
        # Wait for the expected screen ourselves on both initial and repeated delivery.
        send = (
            "--include-stopped-packages",
            "-a",
            "android.intent.action.SEND",
            "-t",
            "text/plain",
            "-p",
            PACKAGE,
            "--es",
            "android.intent.extra.TEXT",
            "https://www.pixiv.net/artworks/71",
        )
        d.shell("am", "force-stop", PACKAGE)
        d.shell("am", "start", *send)
        d.wait("ID · 71", "登录以查看此条目")
        d.choose("登录以查看此条目")
        d.wait("当前资料 · 本地访客")
        d.shell("am", "start", *send)
        d.wait("当前资料 · 本地访客")
        d.choose("Fixture Reader · 42")
        d.wait("ID · 71", "Fixture work 71")
        d.shell("input", "keyevent", "4")
        d.wait("id:home-account")
    assert trace.read_bytes().count(b"detail-71\t200") == 1
    print(
        d.serial,
        "offline guest share: duplicate received during sign-in, original work loaded once, one Back returned home",
    )


def check_feeds(d, trace):
    with recording(d, trace):
        account(d, "Fixture Reader · 42", "offline-refresh")
        open_discovery(d)
        previous = None
        for label, first in (("发现新作", 121), ("关注新作", 131), ("好 P 友作品", 141), ("排行榜", 111)):
            d.choose("作品来源")
            d.choose(label)
            first_card, second_card = (f"Fixture work {n}" for n in (first, first + 1))
            screen = d.wait(first_card)
            assert previous not in screen
            d.wait("当前账号无权查看此内容", first_card)
            d.choose("id:discover-retry")
            d.wait(first_card, second_card)
            previous = second_card
        mode = next(text for text in d.screen() if text.startswith("榜单模式 · "))
        d.choose(mode)
        d.choose("周榜")
        screen = d.wait("该日期的榜单为空")
        assert previous not in screen
    rows = [line.split("\t") for line in trace.read_text().splitlines() if line.strip()]
    for source in ("rank", "new", "following", "friends"):
        assert [row[3] for row in rows if row[2] == source + "-next"] == ["403", "200"]
    assert any(row[2:] == ["empty-week", "200"] for row in rows)
    print(
        d.serial,
        "four additional discovery sources retained or replaced the correct cards, retried the cursor and showed an empty weekly chart",
    )


def check_compose(d, trace, *, media=False):
    # Use a fresh thread so a previous interrupted test keeps its recoverable draft.
    work_id = 1000 + int(uuid.uuid4().hex[:9], 16)
    routes = responses(work_id)
    assets = [
        ("/common/images/emoji/101.png", "emoji-pixels", (27, 205, 117)),
        ("/common/images/stamp/generated-stamps/301_s.jpg", "stamp-pixels", (237, 80, 146)),
    ]
    avatar_color = (116, 88, 219)
    if media and PACKAGE == UI_PACKAGE:
        avatar_path = f"/ui-avatar/comment-{work_id}.png"
        assets.append((avatar_path, "comment-avatar", avatar_color))
        thread = next(route for route in routes if route["name"] == "composer-root")
        for _, response in thread["replies"]:
            for row in response["comments"]:
                row["user"] = {**row["user"], "profile_image_urls": {"medium": "https://s.pximg.net" + avatar_path}}
    if media:
        for path, name, color in assets:
            buf = io.BytesIO()
            Image.new("RGB", (32, 32), color).save(buf, "PNG")
            routes.append(
                {
                    "method": "GET",
                    "host": "s.pximg.net",
                    "path": path,
                    "name": name,
                    "replies": [(200, {"fixture_png": list(buf.getvalue())})],
                }
            )
    with recording(d, trace, routes):
        account(d, "Fixture Reader · 42", "offline-refresh")
        d.shell(
            "am",
            "start",
            "-W",
            "-a",
            "android.intent.action.VIEW",
            "-d",
            f"pixeval://illust/{work_id}",
            "-p",
            PACKAGE,
        )
        d.tap(reveal(d, "作品评论"))
        d.wait("暂无评论")
        d.choose("写评论")
        inspect_layout = media and PACKAGE == UI_PACKAGE
        type_in(d, "id:comment-draft" if inspect_layout else "评论草稿", "Sea")
        if inspect_layout:
            from navigation_shell import bounds, snapshot
            evidence = trace.parent
            snapshot(d, evidence, "composer", ids=("comment-draft", "comment-count"), text="3/140")
        d.choose("表情")
        if inspect_layout:
            snapshot(d, evidence, "emoji-picker", ids=("comment-emoji-normal",))

        def choose_preview(label):
            bounds = d.wait(label)[label]
            # Tap the lower portion of the item, below its image preview.
            x, y, right, bottom = bounds
            d.shell("input", "tap", str((x + right) // 2), str(bottom - max(2, (bottom - y) // 7)))
            screen = d.screen()
            if label in screen:
                d.tap(screen[label])

        choose_preview("normal")
        d.wait(f"{len('Sea(normal)')}/140")
        d.choose("发送评论")
        d.wait("已发送", "Sea", "(normal)")
        d.choose("贴纸")
        if inspect_layout:
            snapshot(d, evidence, "stamp-picker", ids=("comment-stamp-301",))
        choose_preview("贴纸 301")
        d.choose("发送所选贴纸")
        d.wait("已发送", "Pixiv 贴纸")
        d.choose("收起编辑器")
        d.wait("Pixiv 贴纸", "Sea", "(normal)")
        if inspect_layout:
            nodes, _ = snapshot(d, evidence, "thread", ids=("comment-row-301", "comment-row-302", "comment-author-302"))
            first = bounds(nodes["comment-row-302"])
            next_row = bounds(nodes["comment-row-301"])
            assert first[3] <= next_row[1], f"Comment rows overlap or sort incorrectly: {first}, {next_row}"
        if media:
            for _ in range(12):
                screenshot = subprocess.check_output(
                    ["adb", "-s", d.serial, "exec-out", "screencap", "-p"], timeout=30
                )
                pixels = Image.open(io.BytesIO(screenshot)).convert("RGB")
                counts = {rgb: count for count, rgb in pixels.getcolors(pixels.width * pixels.height)}
                if all(counts.get(rgb, 0) >= 16 for _, _, rgb in assets):
                    if inspect_layout:
                        from home_rail import logical_image
                        author = bounds(nodes["comment-author-302"])
                        box = (first[0], first[1], author[0], author[3])
                        crop = logical_image(d, screenshot).crop(box)
                        palette = dict((rgb, count) for count, rgb in crop.getcolors(crop.width * crop.height))
                        fraction = palette.get(avatar_color, 0) / (crop.width * crop.height)
                        (evidence / "avatar.json").write_text(json.dumps({"row": first, "author": author, "sample": box,
                            "rgb": avatar_color, "fraction": fraction}, indent=2), encoding="utf-8")
                        assert fraction >= .08, f"The fixture avatar was not rendered beside its author: {box}, {fraction}"
                    trace.with_suffix(".png").write_bytes(screenshot)
                    break
                time.sleep(0.4)
            else:
                raise AssertionError("Expected emoji and sticker colors together in the rendered thread")
    log = trace.read_bytes()
    for route in (b"post-text-emoji", b"post-stamp"):
        assert log.count(route + b"\t200") == 1
    assert log.count(b"composer-root\t200") == 3
    if inspect_layout:
        assert b"comment-avatar\t200" in log
    print(
        d.serial,
        "offline comments: text and inline emoji, then a sticker; exactly two writes and two list refreshes",
    )
    if media:
        print(d.serial, "confirmed both fixture image colors in the displayed comments")


def check_profile(d, trace):
    routes = responses()
    inspect_ui = PACKAGE == UI_PACKAGE
    avatar_color = (38, 174, 129)
    if inspect_ui:
        path = "/ui-account/" + uuid.uuid4().hex + ".png"
        for name in ("synthetic-login", "own-profile"):
            row = next(r for r in routes if r["name"] == name)
            row["replies"][0][1]["user"]["profile_image_urls"] = {"medium": "https://i.pximg.net" + path}
        data = io.BytesIO()
        Image.new("RGB", (64, 64), avatar_color).save(data, "PNG")
        routes.append({"method": "GET", "host":"i.pximg.net", "path":path, "name":"profile-avatar",
                       "replies":[(200, {"fixture_png":list(data.getvalue())})]})

    def image_evidence(name, avatar, header):
        from home_rail import logical_image
        from navigation_shell import bounds, snapshot
        nodes, _ = snapshot(d, trace.parent, name, ids=(header,))
        x, y, right, bottom = bounds(nodes[avatar] if avatar in nodes else nodes[header])
        box = (x, y, min(right, x + bottom - y), bottom)
        for _ in range(20):
            raw = subprocess.check_output(["adb", "-s", d.serial, "exec-out", "screencap", "-p"], timeout=30)
            crop = logical_image(d, raw).crop(box)
            fraction = sum(n for n, color in crop.getcolors(crop.width * crop.height) if color == avatar_color) / (crop.width * crop.height)
            if fraction >= .35:
                (trace.parent / (name + "-avatar.png")).write_bytes(raw)
                (trace.parent / (name + "-avatar.json")).write_text(json.dumps({"box":box, "color":avatar_color, "fraction":fraction}), encoding="utf-8")
                return
            time.sleep(.25)
        raise AssertionError(f"The expected profile avatar did not render at {box}: {fraction}")

    with recording(d, trace, routes):
        if inspect_ui:
            # Save the fresh avatar URL through authentication even if the previous test used UID 42.
            start(d)
            d.choose("id:home-account")
            login_token(d, "offline-refresh")
        else:
            account(d, "Fixture Reader · 42", "offline-refresh")
        d.tap(reveal(d, "账号 · Fixture Reader · 42"))
        if inspect_ui:
            image_evidence("account", "account-avatar", "account-identity")
        d.tap(reveal(d, "查看 AI 作品显示设置"))
        if inspect_ui:
            from navigation_shell import snapshot
            def switch_state(name, checked):
                reveal(d, "id:account-ai-switch")
                deadline = time.monotonic() + 30
                while time.monotonic() < deadline:
                    nodes, _ = snapshot(d, trace.parent, name, ids=("account-ai-switch",))
                    switches = [n for n in nodes["account-ai-switch"].iter("node") if n.get("checkable") == "true"]
                    if len(switches) == 1 and switches[0].get("checked") == checked and switches[0].get("enabled") == "true":
                        return
                raise AssertionError((name, [n.attrib for n in nodes["account-ai-switch"].iter("node")]))
            switch_state("ai-on", "true")
            d.choose("id:account-ai-switch")
            switch_state("ai-off", "false")
        else:
            d.wait("Pixiv 账号 · 显示 AI 作品")
            d.choose("隐藏 AI 作品")
            d.wait("Pixiv 账号 · 隐藏 AI 作品")
        d.choose("刷新 AI 作品显示设置")
        if inspect_ui:
            switch_state("ai-reloaded", "false")
        else:
            d.wait("Pixiv 账号 · 隐藏 AI 作品")
        d.tap(reveal(d, "复制我的 UID"))
        reveal(d, "已复制 UID", "已请求复制 UID")
        d.tap(reveal(d, "我的个人主页"))
        d.wait("UID · 42", "@fixture-reader")
        if inspect_ui:
            image_evidence("own-profile", "own-profile-avatar", "own-profile-identity")
        d.shell("input", "keyevent", "4")
        d.wait("当前资料 · Fixture Reader · 42")
    observed = trace.read_bytes()
    assert observed.count(b"ai-setting\t200") == 2 and observed.count(b"hide-ai\t200") == 1
    assert b"own-profile\t200" in observed
    if inspect_ui:
        assert b"profile-avatar\t200" in observed
    print(
        d.serial,
        "offline profile: read, changed and reloaded the AI preference; copied UID and opened its own profile",
    )


def check_membership(d, trace):
    with recording(d, trace):
        for name, key, allowed in [
            ("Fixture Reader · 42", "offline-refresh", False),
            ("Fixture Premium · 44", "offline-premium", True),
        ]:
            account(d, name, key)
            open_search(d)
            type_in(d, "关键词或 ID", "fox")
            d.choose("搜索条件")
            d.tap(reveal(d, "id:search-option-sort-popular_desc"))
            d.choose("id:search-filter-apply")
            d.wait("搜索条件 · 1")
            d.choose("搜索关键词")
            if allowed:
                d.wait("Fixture work 71")
            else:
                d.wait("按人气排序需要 Pixiv Premium")
                assert b"premium-search" not in app_file(d, "read", "requests.tsv")
        account(d, "Fixture Reader · 42", "offline-refresh")
    assert trace.read_bytes().count(b"premium-search\t200") == 1
    print(
        d.serial,
        "offline profiles: same search blocked for ordinary user, popular_desc reached the fixture once for Premium, switched back to UID 42",
    )


def check_tab_owners(d, trace):
    from navigation_shell import input_value, snapshot

    if d.package != PACKAGE:
        raise ValueError("This test requires the isolated file-backed transport")
    out = trace.with_suffix(".tabs")
    out.mkdir(parents=True, exist_ok=True)
    reader, premium = "Fixture Reader · 42", "Fixture Premium · 44"

    def search_state(step, draft=None):
        nodes, _ = snapshot(d, out, step, ids=("search-words", "nav-tab-Home"), text=draft)
        value = input_value(nodes)
        if draft is None:
            assert navigation_alias(value) in ("", "关键词、标签或数字 ID"), (step, value)
        else:
            assert value == draft, (step, value, draft)
        return value

    with recording(d, trace):
        # Seed both fixed accounts in the mock APK before observing a single process.
        account(d, premium, "offline-premium")
        switch_from_home(d, reader, "offline-refresh")
        pid = d.shell("pidof", d.package)
        assert pid
        open_search(d)
        search_state("reader-first")
        type_in(d, "关键词或 ID", "7")
        search_state("reader-draft", "7")
        d.choose("id:nav-tab-Home")
        open_search(d)
        search_state("reader-restored", "7")
        d.choose("id:nav-tab-Home")
        switch_from_home(d, premium, "offline-premium")
        open_search(d)
        search_state("premium-first")
        type_in(d, "关键词或 ID", "4")
        search_state("premium-draft", "4")
        d.choose("id:nav-tab-Home")
        switch_from_home(d, reader, "offline-refresh")
        open_search(d)
        search_state("reader-returned")
        assert d.shell("pidof", d.package) == pid, "The app restarted during the account switches"
        d.choose("id:nav-tab-Home")
    print(d.serial, "fixed account 42 retained draft 7 across tabs; switches 42→44→42 cleared both drafts in PID", pid)


def check_novels(d, trace):
    with recording(d, trace):
        account(d, "Fixture Reader · 42", "offline-refresh")
        d.shell(
            "am", "start", "-W", "-a", "android.intent.action.VIEW", "-d", "pixeval://novel/81", "-p", PACKAGE
        )
        d.tap(reveal(d, "在线阅读小说"))
        d.wait("目录 · 2 / 3")
        if PACKAGE == UI_PACKAGE:
            from navigation_shell import snapshot
            snapshot(d, trace.parent, "restored-online-marker", text="目录 · 2 / 3")
        d.choose("下一页")
        d.wait("目录 · 3 / 3")
        until = time.monotonic() + 15
        while b"save-third-page\t200" not in app_file(d, "read", "requests.tsv"):
            if time.monotonic() > until:
                raise AssertionError("Reader did not save the one-based marker")
            time.sleep(0.3)
        d.choose("切换前后篇")
        d.choose("系列下一篇 · Book 82")
        d.wait("Book 82", "目录 · 1 / 3")
        if PACKAGE == UI_PACKAGE:
            snapshot(d, trace.parent, "next-series-entry", text="目录 · 1 / 3")
        d.choose("切换前后篇")
        d.choose("系列上一篇 · Book 81")
        d.wait("Book 81", "目录 · 2 / 3")
    log = trace.read_bytes()
    assert b"marker-list\t200" in log and log.count(b"save-third-page\t200") == 1
    print(
        d.serial,
        "offline novels: marker restored page 2, page 3 sent once, read next and previous series entries",
    )


def check_subscriptions(d, trace):
    target = str(int(uuid.uuid4().hex[:9], 16))
    first = int(target) * 10 + 1
    routes = responses()
    records = []
    routes.append(
        {
            "name": "subscription-author",
            "method": "GET",
            "host": "app-api.pixiv.net",
            "path": "/v2/user/detail",
            "query": {"user_id": target},
            "replies": [
                [200, {"user": {"id": int(target), "name": "Writer", "account": "fixture"}, "profile": {}}]
            ],
        }
    )
    for novel_id in (first, first + 1):
        title = f"Sub {novel_id}"
        records.append(
            {
                "id": novel_id,
                "title": title,
                "user": {"id": int(target), "name": "Writer", "account": "fixture"},
                "image_urls": {},
                "create_date": "2025-01-01T00:00:00Z",
            }
        )
        routes.append(
            {
                "name": f"body-{novel_id}",
                "method": "GET",
                "host": "app-api.pixiv.net",
                "path": "/webview/v2/novel",
                "query": {"id": str(novel_id)},
                "replies": [
                    [200, {"novel": {"id": novel_id, "title": title, "text": "First page[newpage]Second page"}}]
                ],
            }
        )
    routes.insert(
        0,
        {
            "name": "posted-novels",
            "method": "GET",
            "host": "app-api.pixiv.net",
            "path": "/v1/user/novels",
            "query": {"user_id": target},
            "replies": [[200, {"novels": records[:1]}], [200, {"novels": records[::-1]}]],
        },
    )
    with recording(d, trace, routes):
        account(d, "Fixture Reader · 42", "offline-refresh")
        open_downloads(d)
        d.tap(reveal(d, "订阅下载"))
        d.choose("添加订阅")
        type_in(d, "id:subscription-target", target)
        d.tap(reveal(d, "id:subscription-kind-2"))
        d.choose("保存订阅")
        folder = "展开文件夹 " + target
        header = reveal(d, folder)
        def latest_tree():
            return ET.fromstring(d.adb("exec-out", "cat", "/data/local/tmp/pixeval-chapter-window.xml"))
        tree = latest_tree()
        parents = {child: parent for parent in tree.iter("node") for child in parent}
        card = next(n for n in tree.iter("node") if navigation_alias(n.get("content-desc","")) == folder)
        while card is not None and not card.get("resource-id","").startswith("subscription-folder-"):
            card = parents.get(card)
        assert card is not None, f"Source {target} has no subscription card"
        card_id = card.get("resource-id")
        def control(label):
            tree = latest_tree()
            card = next((n for n in tree.iter("node") if n.get("resource-id") == card_id), None)
            if card is not None:
                return next((n for n in card.iter("node") if any(navigation_alias(n.get(attr,"")) == label
                             for attr in ("text","content-desc"))), None)
            return None
        d.tap(header)
        for added, total in [(1, 1), (1, 2), (0, 2)]:
            # The overview can leave an expanded card's actions beyond the viewport.
            reveal(d, "同步此项")
            sync = control("同步此项")
            assert sync is not None, f"Sync action is outside the card for source {target}"
            d.tap(tuple(map(int, re.findall(r"-?\d+", sync.get("bounds")))))
            progress = f"同步完成 · 本轮新增 {added} · 已完成 {total}/{total} · 出错 0"
            deadline = time.monotonic() + 65
            while time.monotonic() < deadline:
                screen = d.screen()
                if progress in screen and control(progress) is not None:
                    break
                if "刷新" in screen:
                    d.tap(screen["刷新"])
                time.sleep(0.4)
            else:
                raise AssertionError((progress, list(screen)))
            print(d.serial, "subscription", progress, flush=True)
    assert trace.read_bytes().count(b"posted-novels\t200") >= 3
    for novel_id in (first, first + 1):
        assert trace.read_bytes().count(f"body-{novel_id}\t200".encode()) == 1
        path = f"{d.data_root}/accounts/42/downloads/{novel_id}/novel.txt"
        assert d.shell("cat", path) == "First page[newpage]Second page"


def check_talkback(d, trace):
    from talkback import check as accessibility

    with recording(d, trace):
        account(d, "Fixture Reader · 42", "offline-refresh")
        d.shell(
            "am", "start", "-W", "-a", "android.intent.action.VIEW", "-d", "pixeval://illust/71", "-p", PACKAGE
        )
        reveal(d, "作品评论")
        accessibility(d, "comments")


def check_images(d, trace):
    if d.package != PACKAGE or not d.serial.startswith("emulator-") or d.shell("id", "-u") != "0":
        raise RuntimeError("Use the dedicated offline fixture on a rooted test AVD")
    with recording(d, trace):
        pick_image(d, evidence=trace.parent, keep_selection=True)
        d.tap(reveal(d, "id:image-key-toggle"))
        reveal(d, "id:sauce-key")
        type_in(d, "id:sauce-key", "offline-fixture")
        d.tap(reveal(d, "id:image-search-submit"))
        reveal(d, "SauceNAO 额度暂不可用，请在 30 秒后重试")
        d.tap(reveal(d, "发送图片并检索"))
        reveal(d, "没有找到匹配作品")
        d.tap(reveal(d, "发送图片并检索"))
        reveal(d, "96.25%")
        from navigation_shell import snapshot
        snapshot(d, trace.parent, "match", ids=("image-similarity-0", "image-platform-0"), text="danbooru")
        d.tap(reveal(d, "打开来源作品"))
        reveal(d, "来源站当前不可用或作品已移除")
        d.tap(reveal(d, "打开来源作品"))
        reveal(d, "下载来源原图")
        # Danbooru normalizes tag underscores to spaces in its native parser.
        for section, tags in (("画师", ("fixture artist",)), ("常规标签", ("sea", "sky"))):
            reveal(d, section)
            for tag in tags:
                reveal(d, tag)
        snapshot(d, trace.parent, "booru-source", ids=("image-source-card",), text="sky")
    calls = [line.split("\t") for line in trace.read_text().splitlines() if line.strip()]
    assert [r[3] for r in calls if r[2] == "image-search"] == ["429", "200", "200"], calls
    assert [r[3] for r in calls if r[2] == "image-source"] == ["404", "200"], calls
    print(
        d.serial,
        "offline image search: quota, no matches, Danbooru result, source failure and explicit recovery passed",
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("trace", type=Path)
    checks = {
        "social": check,
        "images": check_images,
        "membership": check_membership,
        "tab-owners": check_tab_owners,
        "profile": check_profile,
        "compose": check_compose,
        "navigation": check_navigation,
        "media": partial(check_compose, media=True),
        "feeds": check_feeds,
        "novels": check_novels,
        "subscriptions": check_subscriptions,
        "talkback": check_talkback,
        "resume": check_resume,
        "tablet": check_tablet,
    }
    modes = parser.add_mutually_exclusive_group()
    for name in checks:
        modes.add_argument("--" + name, dest="scenario", action="store_const", const=name)
    parser.set_defaults(scenario="social")
    args = parser.parse_args()
    if args.scenario == "tab-owners" and PACKAGE != UI_PACKAGE:
        parser.error("Set PIXEVAL_UI_OFFLINE=1 to select the isolated full-app UI fixture")
    device = Device(args.serial, PACKAGE)
    if not args.serial.startswith("emulator-") or device.shell("id", "-u") != "0":
        parser.error("Use a rooted, isolated emulator")
    installed = device.shell("pm", "path", PACKAGE)
    if not installed.startswith("package:"):
        parser.error("The offline application is not installed")
    with tempfile.TemporaryDirectory() as tmp:
        apk = Path(tmp) / "installed.apk"
        device.adb("pull", installed.removeprefix("package:"), str(apk))
        with ZipFile(apk) as archive:
            native = archive.read("lib/x86_64/libnsh.so")
        if b"No fixture response" not in native or b"responses.json" not in native:
            parser.error("Installed APK lacks the file-backed transport; stopping before launch")
        if args.scenario == "media" and b"fixture_png" not in native:
            parser.error("Installed fixture lacks image response support")
    with without_network(device):
        checks[args.scenario](device, args.trace)
