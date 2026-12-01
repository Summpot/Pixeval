"""Check guest social routes in Pixeval and fixed-response relation/comment components in separate APKs."""

import argparse
import time

from chapter_turns import PACKAGE, Device, reveal, open_more


def start(d):
    if not d.serial.startswith("emulator-") or d.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use a disposable Android emulator")
    d.shell("am", "start", "-S", "-W", "-n", d.package + "/com.longbridge.nsh.AppActivity")


def guest(d):
    start(d)
    open_more(d)
    d.tap(reveal(d, "导航 · 特辑"))
    d.choose("特辑分类 · 全部特辑")
    d.choose("教程")
    d.wait("特辑分类 · 教程", "登录以浏览此列表")
    d.choose("登录以浏览此列表")
    d.wait("当前资料 · 本地访客")
    d.shell("input", "keyevent", "4")
    d.wait("特辑分类 · 教程")
    for route, work_id in (("illust", "71"), ("novel", "72")):
        d.shell(
            "am",
            "start",
            "-W",
            "-a",
            "android.intent.action.VIEW",
            "-d",
            f"pixeval://{route}/{work_id}",
            "-p",
            PACKAGE,
        )
        screen = d.wait("ID · " + work_id, "登录以查看此条目")
        assert "作品评论" not in screen
        d.choose("登录以查看此条目")
        d.wait("当前资料 · 本地访客")
        d.shell("input", "keyevent", "4")
        d.wait("ID · " + work_id, "登录以查看此条目")
    print(d.serial, "candidate: tutorial category retained, guest sign-in returned to artwork 71 and novel 72")


def type_in(d, label, value):
    d.choose(label)
    d.shell("input", "text", value)
    if "mInputShown=true" in d.shell("dumpsys", "input_method"):
        d.shell("input", "keyevent", "4")
        until = time.monotonic() + 5
        while "mInputShown=true" in d.shell("dumpsys", "input_method"):
            if time.monotonic() > until:
                raise RuntimeError("The input method did not close")
            time.sleep(0.1)


def relations(d):
    start(d)
    d.choose("打开详情")
    d.choose("管理收藏")
    d.wait("尚未收藏")
    d.choose("私密")
    type_in(d, "收藏标签", "sea")
    d.choose("添加收藏标签")
    d.choose("保存收藏")
    d.wait("列表：私密 · sea；写入 1；刷新 1")
    d.choose("拒绝更改")
    d.choose("管理收藏")
    d.wait("已私密收藏")
    d.choose("取消收藏")
    d.shell("input", "keyevent", "4")
    d.choose("结束请求")
    d.wait("列表：私密 · sea；写入 2；刷新 2")
    d.choose("丢失回执")
    d.choose("管理收藏")
    d.wait("已私密收藏")
    d.choose("取消收藏")
    d.shell("input", "keyevent", "4")
    d.choose("返回列表")
    d.choose("结束请求")
    d.wait("列表：未收藏；写入 3；刷新 3")
    d.choose("打开详情")
    d.choose("管理收藏")
    d.wait("尚未收藏")
    print(
        d.serial,
        "relation fixture: private bookmark and tag saved, 403 retained state, lost reply reconciled after leaving detail",
    )


def comments(d):
    start(d)
    d.choose("Open editor fixture")
    type_in(d, "评论草稿", "draft71")
    d.wait("7/140")
    d.choose("发送评论")
    d.choose("Close editor fixture")
    d.choose("Lose reply")
    d.wait("List draft71 · Writes 1 · Reads 1")
    d.choose("Open editor fixture")
    d.wait("已核对，返回编辑", "draft71")
    d.choose("已核对，返回编辑")
    d.wait("评论草稿", "7/140", "List draft71 · Writes 1 · Reads 1")
    print(
        d.serial,
        "comment fixture: lost response after leaving editor; one write, one list refresh, original draft recovered",
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("scenario", choices=["guest", "relations", "comments"])
    args = parser.parse_args()
    package, check = {
        "guest": (PACKAGE, guest),
        "relations": ("io.github.pixeval.tests.relations", relations),
        "comments": ("io.github.pixeval.tests.commenteditor", comments),
    }[args.scenario]
    check(Device(args.serial, package))
