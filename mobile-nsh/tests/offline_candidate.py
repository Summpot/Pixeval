"""Build the normal Android UI with file-backed HTTP responses under a separate application ID."""

import argparse
import json
import os
import subprocess
import tempfile
from pathlib import Path
from zipfile import ZipFile

LEGACY_PACKAGE = "io.github.pixeval.tests.offline"
UI_PACKAGE = "io.github.pixeval.tests.uioffline"
# Device tests import PACKAGE. Only these two isolated fixture packages are selectable.
PACKAGE = UI_PACKAGE if os.environ.get("PIXEVAL_UI_OFFLINE") == "1" else LEGACY_PACKAGE


def install_fixture_source(name, destination, package_id, project):
    template = project / "tests/fixtures" / name
    if package_id == LEGACY_PACKAGE and not template.is_file():
        # Historical build revisions can predate the test transport itself.
        template = Path(__file__).parent / "fixtures" / name
    source = template.read_text(encoding="utf-8")
    directory = f"/data/user/0/{LEGACY_PACKAGE}/files"
    if source.count(directory) != 1 or package_id not in (LEGACY_PACKAGE, UI_PACKAGE):
        raise ValueError(f"Review the private fixture directory in {name}")
    destination.write_text(source.replace(directory, f"/data/user/0/{package_id}/files"), encoding="utf-8")


def add_decode_probe(project, package_id=LEGACY_PACKAGE):
    source = project / "native/src/original_pixels.rs"
    gate = source.parent / "offline_decode_probe.rs"
    install_fixture_source("offline_decode_probe.rs", gate, package_id, project)
    code = source.read_text(encoding="utf-8")
    guard = "        if epoch() != owner || global::<Selection>().get_untracked().0 != key {"
    selection = "        let info = PixelInfo {"
    if code.count(guard) != 1 or code.count(selection) != 1 or code.index(selection) < code.index(guard):
        raise ValueError("Review the original-pixel publication guard before instrumenting it")
    source.write_text(
        code.replace(
            guard,
            """        let probe = blocking(offline_decode_probe::wait_after_decode).await.map_err(|e| e.to_string())?;
"""
            + guard
            + """
            offline_decode_probe::record(&probe, "discarded");""",
        ).replace(
            selection,
            '        offline_decode_probe::record(&probe, "accepted");\n        let info = PixelInfo {',
        )
        + '\n#[path = "offline_decode_probe.rs"] mod offline_decode_probe;\n',
        encoding="utf-8",
    )


def prepare(revision, staging, decode_probe=False, ui_fixture=False):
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
    project = staging / "mobile-nsh"
    package_id = UI_PACKAGE if ui_fixture else LEGACY_PACKAGE
    install_fixture_source("m6_transport.rs", module, package_id, project)
    client.write_text(
        source.replace(original, "transport: Arc::new(RwLock::new(Some(Arc::new(m6_transport::Offline)))),")
        + "\nmod m6_transport;\n",
        encoding="utf-8",
    )
    if decode_probe:
        add_decode_probe(project, package_id)
    manifest = project / "nsh.json"
    config = json.loads(manifest.read_text(encoding="utf-8"))
    config.update(id=package_id, name="Pixeval UI Offline Fixture" if ui_fixture else "Pixeval Offline Fixture")
    manifest.write_text(json.dumps(config, ensure_ascii=False, indent=2), encoding="utf-8")
    return project


def build(revision, staging, output, nsh, decode_probe=False, ui_fixture=False):
    package(prepare(revision, staging, decode_probe, ui_fixture), output, nsh)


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
    package_id = json.loads((project / "nsh.json").read_text(encoding="utf-8"))["id"]
    if package_id not in (LEGACY_PACKAGE, UI_PACKAGE):
        raise ValueError("Expected a dedicated offline fixture package")
    with ZipFile(apk) as archive:
        native = archive.read("lib/x86_64/libnsh.so")
    directory = f"/data/user/0/{package_id}/files".encode()
    if not all(marker in native for marker in (b"No fixture response", b"responses.json", b"fixture_png", directory)):
        raise ValueError("Packaged native library lacks the offline transport")
    if native != (project / ".nsh/rust/android-release/lib/x86_64/libnsh.so").read_bytes():
        raise ValueError("The packaged ELF differs from this build's Android library")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("revision")
    parser.add_argument("staging", type=Path, help="new directory for the selected revision")
    parser.add_argument("output", type=Path)
    parser.add_argument("--nsh", default="nsh")
    parser.add_argument("--ui-fixture", action="store_true",
                        help="build the separate UI acceptance package; run its tests with PIXEVAL_UI_OFFLINE=1")
    parser.add_argument(
        "--decode-probe", action="store_true", help="pause an actual decoded original before publication"
    )
    args = parser.parse_args()
    build(args.revision, args.staging, args.output, args.nsh, args.decode_probe, args.ui_fixture)
