"""Extract the symbol from each brand lockup into public/img/marks/.

Run from the project root: uv run python brand/build_marks.py
"""

import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).parent.parent
SVG = "http://www.w3.org/2000/svg"


def main() -> None:
    ET.register_namespace("", SVG)
    out = ROOT / "public" / "img" / "marks"
    out.mkdir(parents=True, exist_ok=True)
    for source in sorted((ROOT / "brand" / "logos").glob("*.svg")):
        mark = ET.Element(f"{{{SVG}}}svg", viewBox="26 18 124 124")
        mark.append(ET.parse(source).getroot().find(f"{{{SVG}}}g"))
        name = source.stem.split("-")[0]
        data = ET.tostring(mark, encoding="unicode") + "\n"
        (out / f"{name}.svg").write_text(data, encoding="utf-8", newline="\n")
        print(name)


if __name__ == "__main__":
    main()
