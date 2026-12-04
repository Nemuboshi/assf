"""Collect fontmetadata goldens with fontTools (ttx's library).

Run from app/:
    uv run --with fonttools python tests/oracle/collect_metadata.py
"""

from __future__ import annotations

import json
from pathlib import Path

from fontTools.ttLib import TTFont

FONTS = [
    ("arial", Path("C:/Windows/Fonts/arial.ttf"), 0),
    ("msyh_ui", Path("C:/Windows/Fonts/msyh.ttc"), 1),
    ("simhei", Path("C:/Windows/Fonts/simhei.ttf"), 0),
    ("embedded", Path(__file__).resolve().parents[1] / "fixtures/embedded_font.ttf", 0),
    ("bahnschrift", Path("C:/Windows/Fonts/bahnschrift.ttf"), 0),
]

NAME_IDS = {
    1: "family",
    2: "subfamily",
    4: "full_name",
    6: "postscript_name",
}


def names(font: TTFont, name_id: int) -> list[str]:
    values: list[str] = []
    for record in font["name"].names:
        if record.nameID != name_id:
            continue
        try:
            value = record.toUnicode()
        except Exception:
            continue
        if value and value not in values:
            values.append(value)
    return values


def main() -> None:
    target = Path(__file__).resolve().parent.parent / "golden/metadata"
    target.mkdir(parents=True, exist_ok=True)
    for case, path, index in FONTS:
        if not path.exists():
            print(f"skip {case}: {path} missing")
            continue
        font = TTFont(path, fontNumber=index)
        os2 = font["OS/2"]
        head = font["head"]
        hhea = font["hhea"]
        maxp = font["maxp"]
        record = {
            "case": case,
            "path": str(path).replace("\\", "/"),
            "face_index": index,
            "face_count": 1,
            "names": {key: names(font, name_id) for name_id, key in NAME_IDS.items()},
            "weight": os2.usWeightClass,
            "units_per_em": head.unitsPerEm,
            "glyph_count": maxp.numGlyphs,
            "ascender": hhea.ascent,
            "descender": hhea.descent,
            "is_variable": "fvar" in font,
            "color_font": "COLR" in font and "CPAL" in font,
            "fs_type": os2.fsType,
            "axes": [
                {
                    "tag": axis.axisTag,
                    "min": axis.minValue,
                    "default": axis.defaultValue,
                    "max": axis.maxValue,
                }
                for axis in (font["fvar"].axes if "fvar" in font else [])
            ],
        }
        # `font.reader` is the SFNT reader; collection length comes from the
        # fontTools collection API.
        try:
            from fontTools.ttLib import TTCollection

            if path.suffix.lower() in {".ttc", ".otc"}:
                record["face_count"] = len(TTCollection(path).fonts)
        except Exception:
            record["face_count"] = 1
        out = target / f"{case}.json"
        out.write_text(json.dumps(record, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        print(f"wrote {out}")


if __name__ == "__main__":
    main()
