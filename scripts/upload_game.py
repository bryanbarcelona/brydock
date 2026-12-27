"""Upload a packed game to R2.

``uv run --with boto3 python scripts/upload_game.py NAME``

Only pieces the bucket does not hold yet are sent. The manifest goes last, so
players never see a version whose pieces are missing. ``--prune`` then deletes the
pieces the new version no longer uses, ``--check`` only reports what would happen.

The key is read from ``~/.brydock-r2.txt`` (``access_key_id=``,
``secret_access_key=``, ``endpoint=``), which is never part of the repository.
"""

import argparse
import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from urllib.parse import urlsplit

import boto3
from botocore.config import Config

ROOT = Path(__file__).resolve().parent.parent
KEY = Path.home() / ".brydock-r2.txt"
BUCKET = "brydock-games"
WORKERS = 8


def connect():
    """Return an S3 client for the account the key file names."""
    lines = KEY.read_text(encoding="utf-8-sig").splitlines()
    values = {name.strip(): value.strip() for name, _, value in (line.partition("=") for line in lines if "=" in line)}
    missing = [name for name in ("access_key_id", "secret_access_key", "endpoint") if not values.get(name)]
    if missing:
        raise SystemExit(f"{KEY} lacks: {', '.join(missing)}")
    address = urlsplit(values["endpoint"])
    return boto3.client(
        "s3",
        # The bucket is named per request, so any path pasted with the address is dropped.
        endpoint_url=f"https://{address.netloc or address.path.strip('/')}",
        aws_access_key_id=values["access_key_id"],
        aws_secret_access_key=values["secret_access_key"],
        region_name="auto",
        config=Config(max_pool_connections=WORKERS, retries={"max_attempts": 8, "mode": "standard"}),
    )


def stored(client, prefix: str) -> set[str]:
    """List the keys under ``prefix``."""
    pages = client.get_paginator("list_objects_v2").paginate(Bucket=BUCKET, Prefix=prefix)
    return {entry["Key"] for page in pages for entry in page.get("Contents", [])}


def upload(name: str, *, check: bool, prune: bool) -> None:
    """Send what the bucket lacks of ``packages/name``."""
    folder = ROOT / "packages" / name
    manifest = json.loads((folder / "manifest.json").read_text(encoding="utf-8"))
    sizes = {piece[0]: piece[2] for file in manifest["files"] for piece in file["chunks"]}
    client = connect()
    there = stored(client, f"{name}/chunks/")
    wanted = {f"{name}/chunks/{piece}": folder / "chunks" / piece for piece in sizes}
    missing = {key: path for key, path in wanted.items() if key not in there}
    total = sum(path.stat().st_size for path in missing.values())
    print(f"{manifest['version']}: {len(missing)} of {len(wanted)} pieces to send, {total:,} bytes", flush=True)
    if check:
        return

    def send(item: tuple[str, Path]) -> None:
        key, path = item
        client.put_object(Bucket=BUCKET, Key=key, Body=path.read_bytes(), ContentType="application/octet-stream")

    with ThreadPoolExecutor(WORKERS) as pool:
        for count, _ in enumerate(pool.map(send, missing.items()), 1):
            if count % 200 == 0:
                print(f"{count}/{len(missing)}", flush=True)
    client.put_object(
        Bucket=BUCKET,
        Key=f"{name}/manifest.json",
        Body=(folder / "manifest.json").read_bytes(),
        ContentType="application/json",
        CacheControl="no-cache",
    )
    print("manifest published")
    if prune:
        unused = sorted(there - wanted.keys())
        for start in range(0, len(unused), 1000):
            batch = [{"Key": key} for key in unused[start : start + 1000]]
            client.delete_objects(Bucket=BUCKET, Delete={"Objects": batch})
        print(f"{len(unused)} unused pieces deleted")


def main() -> None:
    """Read the command line."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("name")
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--prune", action="store_true")
    options = parser.parse_args()
    upload(options.name, check=options.check, prune=options.prune)


if __name__ == "__main__":
    main()
