"""Rebuild a frozen revision in an isolated UI fixture's existing NSH/Cargo cache.

python tests/refresh_offline_candidate.py OLD_TREE NEW_TREE STAGE NEW_OUTPUT --nsh PATH
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from offline_candidate import UI_PACKAGE, package, prepare


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def inventory(directory):
    return {p.relative_to(directory).as_posix(): digest(p)
            for p in directory.rglob("*") if p.is_file()}


def synchronize(previous, wanted, fresh, stage, output):
    # Check every input before replacing anything. A partial refresh may be resumed.
    updated = []
    for name in sorted(previous.keys() | wanted.keys()):
        dest = stage / name
        if not dest.resolve().is_relative_to(stage):
            raise ValueError(f"Fixture input leaves its staging directory: {name}")
        actual = digest(dest) if dest.is_file() else None
        if actual == wanted.get(name):
            continue
        if actual != previous.get(name):
            raise ValueError(f"Unrecognized fixture input: {name}. Use a fresh staging directory.")
        updated.append(name)
    for name in updated:
        dest = stage / name
        if name not in wanted:
            # Preserve retired files with this run's evidence, outside the source tree.
            retired = output / "retired-sources" / name
            retired.parent.mkdir(parents=True, exist_ok=True)
            shutil.move(dest, retired)
            continue
        dest.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile(dir=dest.parent, delete=False) as temp:
            tmp = Path(temp.name)
        try:
            shutil.copyfile(fresh / name, tmp)
            os.replace(tmp, dest)
        finally:
            tmp.unlink(missing_ok=True)
    if any(digest(stage / name) != sha for name, sha in wanted.items()):
        raise ValueError("A final staged input differs from the frozen source")
    return updated


def run(old, new, stage, output, nsh, decode_probe=False):
    root = Path(__file__).resolve().parents[2]
    stage, output = stage.resolve(strict=True), output.resolve()
    if (stage / ".git").exists() or output.is_relative_to(stage) or stage.is_relative_to(output):
        raise ValueError("Use a separate fixture staging tree and a separate, new output directory")
    if json.loads((stage / "mobile-nsh/nsh.json").read_text(encoding="utf-8"))["id"] != UI_PACKAGE:
        raise ValueError("Staging does not contain the dedicated UI offline package")
    output.mkdir(parents=True, exist_ok=False)
    def tree(ref):
        return subprocess.check_output(["git", "rev-parse", "--verify", ref + "^{tree}"], cwd=root,
                                       text=True).strip()
    old, new = tree(old), tree(new)
    with tempfile.TemporaryDirectory() as tmp:
        before, after = Path(tmp) / "before", Path(tmp) / "after"
        prepare(old, before, decode_probe, ui_fixture=True)
        prepare(new, after, decode_probe, ui_fixture=True)
        previous, wanted = inventory(before), inventory(after)
        updated = synchronize(previous, wanted, after, stage, output)
    proof = {"previousTree": old, "sourceTree": new, "fixture": UI_PACKAGE, "updated": updated,
             "inputSHA256": wanted, "decodeProbe": decode_probe}
    (output / "frozen-source.json").write_text(json.dumps(proof, indent=2), encoding="utf-8")
    # Uses the normal bundler's inferred features and verifies the resulting staged ELF against the APK.
    package(stage / "mobile-nsh", output, nsh)
    (apk,) = output.glob("*.apk")
    (output / "apk.sha256").write_text(digest(apk) + "\n", encoding="ascii")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("old", help="previously built frozen Git tree/commit in this fixture")
    parser.add_argument("new", help="next frozen Git tree/commit")
    parser.add_argument("stage", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--nsh", default="nsh")
    parser.add_argument("--decode-probe", action="store_true", help="use when both builds instrument original decoding")
    run(**vars(parser.parse_args()))
