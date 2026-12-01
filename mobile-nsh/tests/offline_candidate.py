"""Build the normal Android UI with file-backed HTTP responses under a separate application ID."""

import argparse
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path
from zipfile import ZipFile

PACKAGE = "io.github.pixeval.tests.offline"


def build(revision, staging, output, nsh):
    root = Path(__file__).resolve().parents[2]
    # Use committed sources and a new directory so the production build never sees the transport.
    staging.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory() as tmp:
        archive = Path(tmp) / "source.zip"
        subprocess.run(["git", "archive", "--format=zip", "-o", str(archive), revision], cwd=root, check=True)
        with ZipFile(archive) as contents:
            contents.extractall(staging)
    client = staging / "crates/pixeval_maho/src/client.rs"
    source = client.read_text(encoding="utf-8")
    original = "transport: Arc::new(RwLock::new(None)),"
    if source.count(original) != 1:
        raise ValueError("Review the Maho constructor before building this fixture")
    module = client.parent / "client/m6_transport.rs"
    module.parent.mkdir(exist_ok=True)
    shutil.copyfile(Path(__file__).parent / "fixtures/m6_transport.rs", module)
    client.write_text(
        source.replace(original, "transport: Arc::new(RwLock::new(Some(Arc::new(m6_transport::Offline)))),")
        + "\nmod m6_transport;\n",
        encoding="utf-8",
    )
    project = staging / "mobile-nsh"
    manifest = project / "nsh.json"
    config = json.loads(manifest.read_text(encoding="utf-8"))
    config.update(id=PACKAGE, name="Pixeval Offline Fixture")
    manifest.write_text(json.dumps(config, ensure_ascii=False, indent=2), encoding="utf-8")
    package(project, output, nsh)


def package(project, output, nsh):
    # The local Cargo build writes inside the generated workspace. Point NSH's
    # artifact lookup at the same directory, even if the caller uses a shared cache.
    if any(output.glob("*.apk")):
        raise FileExistsError(f"Choose a new output directory to preserve the existing APK in {output}")
    env = dict(os.environ, CARGO_TARGET_DIR=str((project / ".nsh/rust/target").resolve()))
    subprocess.run(
        [nsh, "package", "--target", "android", "--abi", "x86_64", "--out", str(output.resolve())],
        cwd=project,
        env=env,
        check=True,
    )
    (apk,) = output.glob("*.apk")
    verify_apk(project, apk)


def verify_apk(project, apk):
    with ZipFile(apk) as archive:
        native = archive.read("lib/x86_64/libnsh.so")
    if not all(marker in native for marker in (b"No fixture response", b"responses.json", b"fixture_png")):
        raise ValueError("Packaged native library lacks the offline transport")
    if native != (project / ".nsh/rust/android-release/lib/x86_64/libnsh.so").read_bytes():
        raise ValueError("The packaged ELF differs from this build's Android library")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("revision")
    parser.add_argument("staging", type=Path, help="new directory for the selected revision")
    parser.add_argument("output", type=Path)
    parser.add_argument("--nsh", default="nsh")
    args = parser.parse_args()
    build(args.revision, args.staging, args.output, args.nsh)
