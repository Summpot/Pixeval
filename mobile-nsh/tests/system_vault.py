"""Exercise Pixeval's unchanged Android vault in a separate application process.

Uses only a dedicated test package and two synthetic credentials. Run on an
unlocked emulator with `nsh` and `adb` on PATH and the pinned NSH runtime.
"""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

from chapter_turns import Device

PACKAGE = "io.github.pixeval.vaultcheck"
NATIVE = Path(__file__).resolve().parents[1] / "native"

RUST = """
mod vault;
use nsh_core::prelude::*;
use std::num::NonZeroU64;
use vault::{PlatformVault, Secret, TokenVault};

/// Exercises synthetic credentials in this test app's private system storage.
#[module]
pub struct Probe;

#[module]
impl Probe {
    /// Runs one step; the driver restarts the process between steps.
    pub async fn run(step: String) -> Result<String, String> {
        blocking(move || {
            let a = NonZeroU64::new(31).unwrap();
            let b = NonZeroU64::new(42).unwrap();
            let vault = PlatformVault;
            if step == "seed" {
                vault.set(None, Secret::SauceNao, "fixture-guest-key")?;
                vault.set(Some(a), Secret::SauceNao, "fixture-a-key")?;
                vault.set(Some(b), Secret::SauceNao, "fixture-b-key")?;
                vault.write(a, "synthetic-one")?;
                vault.write(b, "synthetic-two")?;
                vault.set(Some(a), Secret::Cookie, "fixture=one")?;
                vault.set(Some(b), Secret::Cookie, "fixture=two")?;
            } else if step == "rotate" {
                if vault.read(a)?.as_deref() != Some("synthetic-one") ||
                    vault.read(b)?.as_deref() != Some("synthetic-two") { return Err("restore failed".into()); }
                vault.write(b, "synthetic-rotated")?;
                if vault.get(Some(a), Secret::Cookie)?.as_deref() != Some("fixture=one") ||
                    vault.get(Some(b), Secret::Cookie)?.as_deref() != Some("fixture=two") { return Err("cookie isolation failed".into()); }
                vault.delete(Some(a), Secret::Cookie)?;
                vault.delete(Some(a), Secret::SauceNao)?;
                vault.remove(a)?;
            } else {
                if vault.read(a)?.is_some() || vault.read(b)?.as_deref() != Some("synthetic-rotated") {
                    return Err("isolation failed".into());
                }
                if vault.get(Some(a), Secret::SauceNao)?.is_some() ||
                    vault.get(Some(b), Secret::SauceNao)?.as_deref() != Some("fixture-b-key") ||
                    vault.get(None, Secret::SauceNao)?.as_deref() != Some("fixture-guest-key") {
                    return Err("search key isolation failed".into());
                }
                vault.delete(Some(b), Secret::SauceNao)?;
                vault.delete(None, Secret::SauceNao)?;
                vault.remove(b)?;
                if vault.get(Some(a), Secret::Cookie)?.is_some() ||
                    vault.get(Some(b), Secret::Cookie)?.as_deref() != Some("fixture=two") { return Err("cookie restore failed".into()); }
                vault.delete(Some(b), Secret::Cookie)?;
                if vault.read(b)?.is_some() { return Err("delete failed".into()); }
            }
            Ok(format!("{step} passed"))
        }).await.map_err(|e| e.to_string())?
    }
}

#[native_module("pixeval/vault-probe")]
fn probe(registry: &mut Registry) { registry.module::<Probe>(); }
"""

APP = """
import { mount, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { Window } from "nsh/desktop";
import { Probe } from "pixeval/vault-probe";
function Screen() {
  const result = signal("");
  async function run(step: string) {
    try { result.set(await Probe.run(step)); } catch (e) { result.set(String(e)); }
  }
  return <View class="flex-1 justify-center"><Each of={["seed", "rotate", "verify"]}>
    {(step) => <Button class="min-h-11" onPress={() => run(step())}><Text>{step()}</Text></Button>}
  </Each><Text>{result()}</Text></View>;
}
mount(() => <Window id="main"><Screen /></Window>);
"""


def build(folder, nsh, abi):
    manifest = tomllib.loads((NATIVE / "Cargo.toml").read_text())
    core = manifest["dependencies"]["nsh-core"]
    android = manifest["target"]['cfg(target_os = "android")']["dependencies"]
    src = folder / "native" / "src"
    src.mkdir(parents=True)
    (folder / "nsh.json").write_text(json.dumps(dict(name="VaultProbe", id=PACKAGE, rust="native")))
    (folder / "App.tsx").write_text(APP)
    (src / "lib.rs").write_text(RUST)
    shutil.copyfile(NATIVE / "src/accounts/vault.rs", src / "vault.rs")
    (folder / "native/Cargo.toml").write_text(
        '[package]\nname="vault-probe"\nversion="0.1.0"\nedition="2024"\n[workspace]\n[dependencies]\n'
        f'nsh-core={{ git="{core["git"]}", rev="{core["rev"]}" }}\n'
        + """[target.'cfg(target_os = "android")'.dependencies]\n"""
        + "".join(f'{name}="{android[name]}"\n' for name in ["android-native-keyring-store", "keyring-core"]))
    output = folder / "apk"
    subprocess.run([nsh, "package", "--target", "android", "--abi", abi, "--out", str(output)], cwd=folder, check=True)
    return next(output.glob("*.apk"))


def verify(apk, serial):
    device = Device(serial)
    device.adb("install", "-r", str(apk))
    for step in ["seed", "rotate", "verify"]:
        device.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
        device.choose(step)
        device.wait(step + " passed")
    print(serial, "secure write, restart, rotation, isolated deletion and cleanup passed", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial", nargs="+")
    parser.add_argument("--nsh", default="nsh")
    parser.add_argument("--abi", default="x86_64")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as temp:
        apk = build(Path(temp), args.nsh, args.abi)
        for serial in args.serial:
            verify(apk, serial)
