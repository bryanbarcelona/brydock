"""Fill the download site with the catalogue and its art.

``uv run python scripts/site_files.py``, then ``npx wrangler deploy``. That is all
that adding or changing a title takes.
"""

import json
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SITE = ROOT / "site"
PUBLIC = ROOT / "public"


def content() -> None:
    """Copy the catalogue and every image it names to the site."""
    text = (PUBLIC / "catalog.json").read_text(encoding="utf-8")
    catalog = json.loads(text)
    images = [f"/img/marks/{brand['mark']}.svg" for brand in catalog["brands"]]
    for title in catalog["titles"]:
        images += [title[key] for key in ("cover", "banner") if key in title]
        images += [shot["src"] for shot in title.get("screenshots", [])]
    for folder in ("covers", "shots", "marks"):
        shutil.rmtree(SITE / "img" / folder, ignore_errors=True)
    for image in images:
        target = SITE / image.lstrip("/")
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(PUBLIC / image.lstrip("/"), target)
    shutil.copyfile(
        PUBLIC / "img" / "marks" / "brydock.svg", SITE / "img" / "brydock.svg"
    )
    (SITE / "catalog.json").write_text(text, encoding="utf-8", newline="\n")
    print(f"catalogue and {len(images)} images -> {SITE}")


if __name__ == "__main__":
    content()
