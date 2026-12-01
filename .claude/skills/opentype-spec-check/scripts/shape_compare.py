#!/usr/bin/env python3
"""Shape random strings with two fonts and count the strings that differ.

Usage: shape_compare.py ORIGINAL REBUILT [COUNT [MAX_LENGTH]]

Needs `fonttools` and `uharfbuzz` (install them in a virtual environment
outside the repository). COUNT is 5000 and MAX_LENGTH 8 by default;
MAX_LENGTH is at least 2. A collection (TTC, OTC) is refused: extract the
font to compare first. The strings are drawn from the characters ORIGINAL
maps, each from a window of 80 neighbouring code points so that a string
stays mostly within one script. Glyph IDs are compared, so REBUILT must keep
the glyph order (otfccbuild does by default).

Prints one line: how many strings gave different glyphs, how many gave the
same glyphs at different positions, and the first differing string. Random
strings find common differences; a rule that needs a particular sequence
needs a string written for it.
"""
import random
import sys

import uharfbuzz as hb
from fontTools.ttLib import TTFont, TTLibError


def shape(font, text):
    buf = hb.Buffer()
    buf.add_str(text)
    buf.guess_segment_properties()
    hb.shape(font, buf)
    glyphs = [(i.codepoint, i.cluster) for i in buf.glyph_infos]
    positions = [
        (p.x_advance, p.y_advance, p.x_offset, p.y_offset)
        for p in buf.glyph_positions
    ]
    return glyphs, positions


def code_points_of(path):
    """The characters `path` maps, without control characters (they shape
    to nothing useful). Raises `ValueError` with a message for a file this
    cannot use."""
    try:
        with open(path, "rb") as file:
            if file.read(4) == b"ttcf":
                raise ValueError(
                    f"{path}: a font collection; extract the font to compare first"
                )
        font = TTFont(path, lazy=True)
    except TTLibError as error:
        raise ValueError(f"{path}: {error}") from error
    except OSError as error:
        raise ValueError(f"{path}: {error.strerror}") from error
    cmap = font.getBestCmap() or {}
    return sorted(c for c in cmap if c >= 0x20 and not 0x7F <= c < 0xA0)


def main() -> int:
    if not 3 <= len(sys.argv) <= 5:
        print(__doc__, file=sys.stderr)
        return 2
    original, rebuilt = sys.argv[1], sys.argv[2]
    try:
        count = int(sys.argv[3]) if len(sys.argv) > 3 else 5000
        max_length = int(sys.argv[4]) if len(sys.argv) > 4 else 8
    except ValueError:
        print("COUNT and MAX_LENGTH must be whole numbers", file=sys.stderr)
        return 2
    # A string has at least two characters, so that rules between them
    # apply.
    if count < 1 or max_length < 2:
        print("COUNT must be at least 1 and MAX_LENGTH at least 2", file=sys.stderr)
        return 2
    try:
        code_points = code_points_of(original)
        code_points_of(rebuilt)
    except ValueError as error:
        print(error, file=sys.stderr)
        return 1
    if not code_points:
        print("ORIGINAL maps no characters (it has no usable cmap)", file=sys.stderr)
        return 1
    fonts = [
        hb.Font(hb.Face(open(path, "rb").read())) for path in (original, rebuilt)
    ]
    rnd = random.Random(1)
    glyph_diffs = position_diffs = 0
    first = None
    for _ in range(count):
        start = rnd.randrange(len(code_points))
        window = code_points[start : start + 80]
        text = "".join(
            chr(rnd.choice(window)) for _ in range(rnd.randint(2, max_length))
        )
        (ga, pa), (gb, pb) = (shape(font, text) for font in fonts)
        if ga != gb:
            glyph_diffs += 1
        elif pa != pb:
            position_diffs += 1
        else:
            continue
        first = first or text
    line = (
        f"{count} strings: glyphs differ in {glyph_diffs}, "
        f"positions only in {position_diffs}"
    )
    if first:
        line += ", first: " + " ".join(f"U+{ord(c):04X}" for c in first)
    print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main())
