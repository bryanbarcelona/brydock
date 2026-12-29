"""Add the Mac and Linux builds of a release to its GitHub release.

``uv run python scripts/add_platforms.py``, after the Windows release of the
latest tag is up. GitHub builds the files when the tag is pushed; this fetches
them, signs the updates with the key on this PC and uploads everything.
"""

import json
import os
import shutil
import subprocess
from pathlib import Path

from build import DIST, KEY, RELEASES, ROOT, tagged_version

OTHER = DIST / "other"


def run(*command: str, env: dict[str, str] | None = None) -> str:
    """Run a program found on PATH and return what it printed."""
    program = shutil.which(command[0])
    if program is None:
        raise SystemExit(f"{command[0]} was not found")
    result = subprocess.run(
        [program, *command[1:]], cwd=ROOT, env=env, check=True, capture_output=True, text=True
    )
    return result.stdout


def fetch(tag: str) -> None:
    """Wait for GitHub's build of ``tag`` and download what it made."""
    listed = run("gh", "run", "list", "--workflow", "build", "--branch", tag, "--json", "databaseId")
    runs = json.loads(listed)
    if not runs:
        raise SystemExit(f"GitHub has no build for {tag}; was the tag pushed?")
    number = str(runs[0]["databaseId"])
    run("gh", "run", "watch", number, "--exit-status")
    shutil.rmtree(OTHER, ignore_errors=True)
    run("gh", "run", "download", number, "--dir", str(OTHER))


def sign(file: Path) -> str:
    """Sign ``file`` with the update key and return the signature."""
    env = os.environ | {
        "TAURI_SIGNING_PRIVATE_KEY": KEY.read_text(encoding="utf-8"),
        "TAURI_SIGNING_PRIVATE_KEY_PASSWORD": "",
    }
    run("npx", "--yes", "@tauri-apps/cli@2", "signer", "sign", str(file), env=env)
    return file.with_name(f"{file.name}.sig").read_text(encoding="utf-8")


def add(version: str) -> list[Path]:
    """Sign the downloaded builds, list them in ``latest.json`` and return the files."""
    archive = next(OTHER.rglob("BryDock.app.tar.gz"))
    image = next(OTHER.rglob("BryDock.dmg"))
    appimage = next(OTHER.rglob("BryDock.AppImage"))
    manifest = DIST / "latest.json"
    latest = json.loads(manifest.read_text(encoding="utf-8"))
    if latest["version"] != version:
        raise SystemExit(f"dist/ holds {latest['version']}, not {version}; run build.py first")
    builds = {"darwin-aarch64": archive, "darwin-x86_64": archive, "linux-x86_64": appimage}
    signatures = {file: sign(file) for file in set(builds.values())}
    for platform, file in builds.items():
        latest["platforms"][platform] = {
            "signature": signatures[file],
            "url": f"{RELEASES}/v{version}/{file.name}",
        }
    manifest.write_text(json.dumps(latest) + "\n", encoding="utf-8", newline="\n")
    return [image, archive, appimage, manifest]


if __name__ == "__main__":
    release = tagged_version()
    fetch(f"v{release}")
    files = add(release)
    run("gh", "release", "upload", f"v{release}", *map(str, files), "--clobber")
    print(f"Mac and Linux builds of {release} are on the release")
