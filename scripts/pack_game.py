"""Cut a game build into pieces that BryDock can download one by one.

``uv run --with fastcdc python scripts/pack_game.py BUILD.zip NAME GAME_REPO``

The version is the newest ``v`` tag of the game's repository, as set by
``cz bump``. It must be newer than the one packed last.

``packages/NAME/`` then holds ``manifest.json`` and ``chunks/``, ready to be
uploaded. A piece is named by the checksum of its contents, so a new version only
adds the pieces that changed. Boundaries follow the contents rather than fixed
positions, so data that moved inside a large file is still recognised.
"""

import argparse
import hashlib
import json
import shutil
import subprocess
import tempfile
import zipfile
import zlib
from pathlib import Path, PurePosixPath

from fastcdc import fastcdc

ROOT = Path(__file__).resolve().parent.parent
SMALLEST, TYPICAL, LARGEST = 256 << 10, 1 << 20, 4 << 20
RUNTIME = "Engine/Extras/Redist/en-us/vc_redist.x64.exe"


def cut(source: Path, chunks: Path) -> list[list[object]]:
    """Store the pieces of one file and list them in order."""
    listed: list[list[object]] = []
    if source.stat().st_size == 0:
        return listed
    pieces = fastcdc(str(source), min_size=SMALLEST, avg_size=TYPICAL, max_size=LARGEST, fat=True)
    for piece in pieces:
        data = bytes(piece.data)
        name = hashlib.sha256(data).hexdigest()
        target = chunks / name
        if not target.exists():
            partial = target.with_suffix(".part")
            partial.write_bytes(zlib.compress(data, 6))
            partial.replace(target)
        listed.append([name, len(data), target.stat().st_size])
    return listed


def tagged(repo: Path) -> str:
    """Return the version of the newest tag reachable in ``repo``."""
    git = shutil.which("git")
    if git is None:
        raise SystemExit("git was not found")
    command = [git, "describe", "--tags", "--abbrev=0", "--match", "v[0-9]*"]
    tag = subprocess.run(command, cwd=repo, capture_output=True, text=True, check=True)
    return tag.stdout.strip().removeprefix("v")


def require_newer(version: str, packed: Path) -> None:
    """Stop unless ``version`` is above the one in the ``packed`` manifest."""
    if not packed.is_file():
        return
    last = json.loads(packed.read_text(encoding="utf-8"))["version"]
    if tuple(map(int, version.split("."))) <= tuple(map(int, last.split("."))):
        raise SystemExit(f"{version} is not newer than {last}. Run cz bump in the game's repository first.")


def pack(build: Path, version: str, name: str, launch: str) -> None:
    """Write the manifest and the pieces of ``build``."""
    output = ROOT / "packages" / name
    require_newer(version, output / "manifest.json")
    chunks = output / "chunks"
    chunks.mkdir(parents=True, exist_ok=True)
    files = []
    with zipfile.ZipFile(build) as archive, tempfile.TemporaryDirectory(dir=output) as folder:
        for entry in archive.infolist():
            if entry.is_dir():
                continue
            # Everything sits under one top folder, which is not installed.
            path = PurePosixPath(*PurePosixPath(entry.filename).parts[1:]).as_posix()
            unpacked = Path(folder) / "file"
            with archive.open(entry) as source, unpacked.open("wb") as target:
                shutil.copyfileobj(source, target, 1 << 20)
            files.append({"path": path, "size": entry.file_size, "chunks": cut(unpacked, chunks)})
    paths = {file["path"] for file in files}
    if launch not in paths:
        raise SystemExit(f"{launch} is not in {build.name}")
    manifest = {
        "version": version,
        "launch": launch,
        "runtime": RUNTIME if RUNTIME in paths else None,
        "files": files,
    }
    text = json.dumps(manifest, separators=(",", ":"))
    (output / "manifest.json").write_text(text, encoding="utf-8", newline="\n")
    used = {piece[0]: piece[2] for file in files for piece in file["chunks"]}
    size = sum(file["size"] for file in files)
    print(f"{version}: {len(files)} files, {size:,} bytes, {len(used)} pieces, {sum(used.values()):,} bytes to download")


def main() -> None:
    """Read the command line."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("build", type=Path)
    parser.add_argument("name", help="folder under packages/, and in the bucket")
    parser.add_argument("repo", type=Path, help="the game's repository, for its version")
    parser.add_argument("--launch", default="ProtocolHalcyon.exe")
    options = parser.parse_args()
    pack(options.build, tagged(options.repo), options.name, options.launch)


if __name__ == "__main__":
    main()
