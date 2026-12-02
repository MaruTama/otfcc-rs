#!/usr/bin/env python3
"""Print how other tools read one glyph of a font.

Usage: draw_glyph.py FONT GLYPH [--engine hb|ft|fonttools|all]

GLYPH is a glyph name or a glyph id. Each engine prints the glyph's advance
and the points of its outline, one segment per line, so that two runs (the
original font and the rebuilt one, or a font before and after a change) can
be compared with `diff`.

  hb          HarfBuzz draws the glyph (font units)
  ft          FreeType loads it unhinted and unscaled (font units)
  fonttools   fontTools' pen walks it, components flattened

The engines differ where the formats leave room: only FreeType applies a
CFF FontMatrix, fontTools raises on most of a charstring's arithmetic
operators, and HarfBuzz draws nothing for some. A difference between
engines on the original font is the font's; a difference between the
original and the rebuilt font on one engine is otfcc's.
"""
import argparse
import sys


def glyph_id(path, glyph):
    from fontTools.ttLib import TTFont

    order = TTFont(path, lazy=True).getGlyphOrder()
    if glyph.isdigit():
        gid = int(glyph)
        if gid >= len(order):
            sys.exit(f"{path} has {len(order)} glyphs; there is no glyph {gid}")
        return gid, order[gid]
    if glyph not in order:
        sys.exit(f"{path} has no glyph named {glyph}")
    return order.index(glyph), glyph


def with_hb(path, gid):
    import uharfbuzz as hb

    font = hb.Font(hb.Face(open(path, "rb").read()))
    lines = []
    funcs = hb.DrawFuncs()
    funcs.set_move_to_func(lambda x, y, _: lines.append(f"M {x:g} {y:g}"))
    funcs.set_line_to_func(lambda x, y, _: lines.append(f"L {x:g} {y:g}"))
    funcs.set_quadratic_to_func(
        lambda a, b, x, y, _: lines.append(f"Q {a:g} {b:g} {x:g} {y:g}")
    )
    funcs.set_cubic_to_func(
        lambda a, b, c, d, x, y, _: lines.append(f"C {a:g} {b:g} {c:g} {d:g} {x:g} {y:g}")
    )
    funcs.set_close_path_func(lambda _: lines.append("Z"))
    font.draw_glyph(gid, funcs, None)
    return font.get_glyph_h_advance(gid), lines


def with_ft(path, gid):
    import freetype

    face = freetype.Face(path)
    face.load_glyph(gid, freetype.FT_LOAD_NO_SCALE | freetype.FT_LOAD_NO_HINTING)
    outline = face.glyph.outline
    lines, start = [], 0
    for end in outline.contours:
        for i in range(start, end + 1):
            x, y = outline.points[i]
            on = "on" if outline.tags[i] & 1 else "off"
            lines.append(f"{x} {y} {on}")
        lines.append("Z")
        start = end + 1
    return face.glyph.metrics.horiAdvance, lines


def with_fonttools(path, name):
    from fontTools.pens.recordingPen import DecomposingRecordingPen
    from fontTools.ttLib import TTFont

    font = TTFont(path)
    glyphs = font.getGlyphSet()
    pen = DecomposingRecordingPen(glyphs)
    glyphs[name].draw(pen)
    lines = [
        f"{op} " + " ".join(f"{x:g} {y:g}" for x, y in points)
        for op, points in pen.value
    ]
    return font["hmtx"][name][0], lines


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("font")
    parser.add_argument("glyph")
    parser.add_argument("--engine", default="all", choices=["hb", "ft", "fonttools", "all"])
    args = parser.parse_args()
    gid, name = glyph_id(args.font, args.glyph)
    engines = ["hb", "ft", "fonttools"] if args.engine == "all" else [args.engine]
    for engine in engines:
        try:
            if engine == "hb":
                advance, lines = with_hb(args.font, gid)
            elif engine == "ft":
                advance, lines = with_ft(args.font, gid)
            else:
                advance, lines = with_fonttools(args.font, name)
        except Exception as error:  # an engine that cannot read the glyph is a result
            print(f"== {engine}: glyph {gid} ({name}): FAILED: {type(error).__name__}: {error}")
            continue
        print(f"== {engine}: glyph {gid} ({name}), advance {advance}, {len(lines)} lines")
        print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())
