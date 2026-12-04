"""Generate the ASS `[Fonts]` fixture used by the parser tests.

Run from the repository root:
    uv run --with fonttools python app/tests/fixtures/make_embedded.py

The font is a minimal TrueType face with one `A` glyph; the fixture embeds its
bytes with the UUencode variant libass reads (`ass.c:decode_chars`).
"""

from __future__ import annotations

from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen


def build_font() -> bytes:
    builder = FontBuilder(unitsPerEm=1000, isTTF=True)
    glyph_order = [".notdef", "A"]
    builder.setupGlyphOrder(glyph_order)
    builder.setupCharacterMap({0x41: "A"})

    notdef = TTGlyphPen(None).glyph()
    pen = TTGlyphPen(None)
    pen.moveTo((100, 0))
    pen.lineTo((100, 700))
    pen.lineTo((600, 700))
    pen.lineTo((600, 0))
    pen.closePath()
    glyphs = {".notdef": notdef, "A": pen.glyph()}
    builder.setupGlyf(glyphs)
    builder.setupHorizontalMetrics({".notdef": (700, 0), "A": (700, 0)})
    builder.setupHorizontalHeader(ascent=800, descent=-200)
    builder.setupNameTable(
        {
            "familyName": "ASSF Embedded Test",
            "styleName": "Regular",
            "uniqueFontIdentifier": "ASSF Embedded Test Regular 1.0",
            "fullName": "ASSF Embedded Test Regular",
            "psName": "ASSFEmbeddedTest-Regular",
            "version": "Version 1.0",
            "copyright": "Synthetic test face generated for ASSF fixtures.",
        }
    )
    builder.setupOS2(
        sTypoAscender=800,
        sTypoDescender=-200,
        sTypoLineGap=0,
        usWinAscent=800,
        usWinDescent=200,
        usWeightClass=400,
    )
    builder.setupPost()
    builder.save("/tmp/assf_embedded_test.ttf")
    return Path("/tmp/assf_embedded_test.ttf").read_bytes()


def uuencode(data: bytes) -> str:
    out: list[str] = []
    for offset in range(0, len(data), 3):
        chunk = data[offset : offset + 3]
        value = int.from_bytes(chunk.ljust(3, b"\0"), "big")
        count = len(chunk) + 1
        for index in range(count):
            out.append(chr(33 + ((value >> (18 - 6 * index)) & 0x3F)))
        if len(out) >= 76:
            out.append("\n")
    return "".join(out)


def main() -> None:
    font = build_font()
    encoded = uuencode(font)
    fixture = (
        "[Script Info]\n"
        "Title: embedded font fixture\n"
        "ScriptType: v4.00+\n"
        "[V4+ Styles]\n"
        "Format: Name, Fontname, Fontsize, PrimaryColour, Bold, Italic, Encoding\n"
        "Style: Default,ASSF Embedded Test,24,&H00FFFFFF,0,0,1\n"
        "[Events]\n"
        "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n"
        "Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,A\n"
        "[Fonts]\n"
        "fontname: ASSF Embedded Test\n"
        f"{encoded}\n"
    )
    path = Path(__file__).with_name("embedded_font.ass")
    path.write_text(fixture, encoding="utf-8", newline="\n")
    Path(__file__).with_name("embedded_font.ttf").write_bytes(font)
    print(f"wrote {path} ({len(font)} font bytes)")


if __name__ == "__main__":
    main()
