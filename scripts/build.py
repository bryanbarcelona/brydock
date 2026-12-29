"""Build a signed BryDock installer, with its update manifest, in ``dist/``.

``uv run python scripts/build.py`` builds the version of the latest git tag.

The update key lives outside the repository. Every release must be signed with
the same one, or installed copies refuse it.
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUNDLES = ROOT / "src-tauri" / "target" / "release" / "bundle" / "nsis"
DIST = ROOT / "dist"
KEY = Path.home() / ".tauri" / "brydock.key"
RELEASES = "https://github.com/bryanbarcelona/brydock/releases/download"


def tagged_version() -> str:
    """Return the version of the newest tag reachable from here."""
    git = shutil.which("git")
    if git is None:
        raise SystemExit("git was not found")
    command = [git, "describe", "--tags", "--abbrev=0", "--match", "v*"]
    tag = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, check=True)
    return tag.stdout.strip().removeprefix("v")


def build(version: str) -> None:
    """Build the launcher and its installer as ``version``."""
    if sys.platform == "win32" and not KEY.is_file():
        raise SystemExit(f"Update key missing: {KEY}")
    npx = shutil.which("npx")
    if npx is None:
        raise SystemExit("npx was not found")
    with tempfile.TemporaryDirectory() as folder:
        config = Path(folder) / "config.json"
        settings: dict[str, object] = {"version": version}
        env = dict(os.environ)
        command = [npx, "--yes", "@tauri-apps/cli@2", "build", "--config", str(config)]
        if sys.platform == "win32":
            env["TAURI_SIGNING_PRIVATE_KEY"] = KEY.read_text(encoding="utf-8")
            env["TAURI_SIGNING_PRIVATE_KEY_PASSWORD"] = ""
        else:
            # Mac and Linux builds are made on GitHub, which never holds the
            # update key; they are signed on this PC afterwards.
            settings["bundle"] = {"createUpdaterArtifacts": False}
            if sys.platform == "darwin":
                command += ["--target", "universal-apple-darwin", "--bundles", "app,dmg"]
            else:
                command += ["--bundles", "appimage"]
        config.write_text(json.dumps(settings), encoding="utf-8")
        subprocess.run(command, cwd=ROOT, env=env, check=True)


def collect_other(version: str) -> None:
    """Put a Mac or Linux build in ``dist/`` under names that do not change."""
    shutil.rmtree(DIST, ignore_errors=True)
    DIST.mkdir()
    if sys.platform == "darwin":
        bundles = ROOT / "src-tauri/target/universal-apple-darwin/release/bundle"
        image = bundles / "dmg" / f"BryDock_{version}_universal.dmg"
        shutil.copyfile(image, DIST / "BryDock.dmg")
        tar = shutil.which("tar")
        if tar is None:
            raise SystemExit("tar was not found")
        archive = [tar, "-czf", str(DIST / "BryDock.app.tar.gz"), "BryDock.app"]
        subprocess.run(archive, cwd=bundles / "macos", check=True)
    else:
        bundles = ROOT / "src-tauri/target/release/bundle/appimage"
        image = bundles / f"BryDock_{version}_amd64.AppImage"
        shutil.copyfile(image, DIST / "BryDock.AppImage")
    print(f"{image.name} -> {DIST}")


def collect(version: str) -> None:
    """Put the two files a GitHub release needs in ``dist/``."""
    installer = BUNDLES / f"BryDock_{version}_x64-setup.exe"
    signature = installer.with_name(f"{installer.name}.sig")
    shutil.rmtree(DIST, ignore_errors=True)
    DIST.mkdir()
    shutil.copyfile(installer, DIST / "BryDock-setup.exe")
    latest = {
        "version": version,
        "platforms": {
            "windows-x86_64": {
                "signature": signature.read_text(encoding="utf-8"),
                "url": f"{RELEASES}/v{version}/BryDock-setup.exe",
            }
        },
    }
    manifest = DIST / "latest.json"
    manifest.write_text(json.dumps(latest) + "\n", encoding="utf-8", newline="\n")
    print(f"{installer.name} -> {DIST}")


if __name__ == "__main__":
    if len(sys.argv) != 1:
        raise SystemExit("usage: build.py")
    release = tagged_version()
    build(release)
    if sys.platform == "win32":
        collect(release)
    else:
        collect_other(release)
