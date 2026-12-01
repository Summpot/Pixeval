"""Cold-open a previously readable cached novel and distinguish body loss from position loss."""

import argparse
import hashlib
import json
import uuid
from pathlib import Path

from activity_isolation import A, verified_package, wait_until
from chapter_turns import Device, reveal
from offline_candidate import PACKAGE
from offline_responses import responses
from offline_social import account, app_file, recording, without_network


def run(d, apk, out, observe):
    proof = verified_package(d, apk)
    out.mkdir(parents=True, exist_ok=False)
    work = int(uuid.uuid4().hex[:9], 16)
    routes = responses()
    novel = next(r for r in routes if r["name"] == "novel-81")
    body = next(r for r in routes if r["name"] == "text-81")
    text = "First fixture chapter[newpage]Second fixture chapter[newpage]Final fixture chapter"
    title = f"Cache restart {work}"
    detail = dict(novel["replies"][0][1]["novel"], id=work, title=title)
    routes[:0] = [
        dict(novel, name="cold-detail", query={"novel_id": str(work)}, replies=[(200, {"novel": detail})]),
        dict(
            body,
            name="cold-text",
            query={"id": str(work)},
            replies=[(200, {"novel": {"id": work, "title": title, "text": text}})],
        ),
    ]
    next(r for r in routes if r["name"] == "marker-list")["replies"] = [(200, {"marked_novels": []})]
    proof.update(
        api=d.shell("getprop", "ro.build.version.sdk"),
        serial=d.serial,
        work=work,
        body_sha256=hashlib.sha256(text.encode()).hexdigest(),
        complete=False,
    )

    def open_detail():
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
        d.wait(title)

    def text_requests():
        return app_file(d, "read", "requests.tsv").count(b"cold-text\t200")

    def cache_outcome():
        labels = d.screen()
        for value in ("目录 · 3 / 3", "目录 · 2 / 3", "目录 · 1 / 3", "此资料没有这本小说的阅读缓存"):
            if value in labels:
                return value

    try:
        with without_network(d) as (uid, rules), recording(d, out / "requests.tsv", routes):
            proof.update(test_uid=uid, first_output_rules=rules)
            account(d, A, "offline-refresh")
            open_detail()
            d.tap(reveal(d, "在线阅读小说"))
            d.wait("目录 · 1 / 3")
            d.choose("下一页")
            d.wait("目录 · 2 / 3")
            d.shell("input", "keyevent", "4")
            d.tap(reveal(d, "阅读缓存正文"))
            d.wait("目录 · 2 / 3")
            assert text_requests() == 1
            proof["cached_reader_before_stop"] = True
            d.choose("下一页")
            d.wait("目录 · 3 / 3")
            before = d.shell("pidof", PACKAGE)
            assert before.isdigit()
            d.shell("am", "force-stop", PACKAGE)
            open_detail()
            after = d.shell("pidof", PACKAGE)
            assert after.isdigit() and after != before
            proof["process_ids"] = [before, after]
            d.tap(reveal(d, "阅读缓存正文"))
            proof["cold_cached_reader"] = wait_until(cache_outcome, "No cached reader or explicit miss", 45)
            proof["cold_cache_restored"] = proof["cold_cached_reader"] == "目录 · 3 / 3"
            assert text_requests() == 1
            d.screenshot().save(out / "cold-cache.png")
            if proof["cold_cached_reader"] != "此资料没有这本小说的阅读缓存":
                d.shell("input", "keyevent", "4")
            # With no marker in either server response, only the persisted local position can select page 3.
            d.tap(reveal(d, "在线阅读小说"))
            d.wait("目录 · 3 / 3")
            assert text_requests() == 2
            d.screenshot().save(out / "cold-online-local-position.png")
            proof["online_without_cloud_marker_page"] = 3
            proof["complete"] = True
        if not observe and not proof["cold_cache_restored"]:
            raise AssertionError(proof["cold_cached_reader"])
    finally:
        (out / "result.json").write_text(json.dumps(proof, ensure_ascii=False, indent=2), encoding="utf8")
    print(d.serial, proof["cold_cached_reader"], "online local position 3", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("apk", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--observe", action="store_true", help="record the pre-fix cache outcome")
    args = parser.parse_args()
    run(Device(args.serial, PACKAGE), args.apk, args.output, args.observe)
