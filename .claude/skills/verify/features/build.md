# Build a font from JSON

`otfccbuild` reads the JSON of a dump, which a person may have edited or
written, and writes a TrueType or CFF font.

## Sub-features

- `build-file` builds the JSON file given.
- `build-stdin` reads the JSON from standard input when no file is given.
- `build-optimize` sets how hard it packs: `-O0` to `-O3` (`-O2` turns on
  `--subroutinize`, `--merge-features`, `--short-post`).
- `build-keep` keeps values it would otherwise recompute:
  `--keep-modified-time`, `--keep-average-char-width`,
  `--keep-unicode-ranges`, `--keep-glyph-order`.
- `build-edited` builds JSON that was changed by hand: a glyph added, a
  value changed, a field left out.

## How to get to it (user POV)

- `otfccbuild font.json -o font.ttf`
- `otfccdump font.otf | otfccbuild -O2 -o font.otf`

## Driving it with the command line

Preconditions: the baseline of [README.md](README.md); `mkdir -p target/verify/build`.

- **Make the input.** Run `target/release/otfccdump tests/payload/Cormorant-Medium.otf -o target/verify/build/in.json`.
- **Build.** Run `target/release/otfccbuild target/verify/build/in.json -o target/verify/build/out.otf 2> target/verify/build/out.stderr; echo "exit=$?"; grep -c WARNING target/verify/build/out.stderr`. It prints `exit=0` and `0`. (The line as a whole ends with status 1, which is `grep` finding nothing.)
- **Another tool reads it.** Run `PY scripts/spec-check.py --only structure target/verify/build/out.otf; echo "exit=$?"`. Its last line is `1 fonts, 0 new findings, 0 known, 0 checks skipped`, and it prints `exit=0`: the OpenType Sanitizer accepts the font and fontTools reads every table.
- **An edit takes effect.** Change one value and build again: `PY -c "import json; p = 'target/verify/build/in.json'; d = json.load(open(p, encoding='utf-8')); d['glyf']['A']['advanceWidth'] = 777; json.dump(d, open('target/verify/build/edited.json', 'w'))"`, then `target/release/otfccbuild target/verify/build/edited.json -o target/verify/build/edited.otf`, then `PY -c "from fontTools.ttLib import TTFont; print(TTFont('target/verify/build/edited.otf')['hmtx']['A'][0])"`. It prints `777`.
- **A kept value is kept.** Set a value the build would recompute: `PY -c "import json; d = json.load(open('target/verify/build/in.json', encoding='utf-8')); d['OS_2']['xAvgCharWidth'] = 123; json.dump(d, open('target/verify/build/avg.json', 'w'))"`, then `target/release/otfccbuild target/verify/build/avg.json -o target/verify/build/avg-a.otf && target/release/otfccbuild --keep-average-char-width target/verify/build/avg.json -o target/verify/build/avg-b.otf`, then `PY -c "from fontTools.ttLib import TTFont; print(TTFont('target/verify/build/avg-a.otf')['OS/2'].xAvgCharWidth, TTFont('target/verify/build/avg-b.otf')['OS/2'].xAvgCharWidth)"`. The first number is the average the build computed, and the second is `123`.
- **Optimized build draws the same.** Run `target/release/otfccbuild -O2 target/verify/build/in.json -o target/verify/build/o2.otf`, then `diff <(PY .claude/skills/verify/scripts/draw_glyph.py target/verify/build/out.otf A --engine hb) <(PY .claude/skills/verify/scripts/draw_glyph.py target/verify/build/o2.otf A --engine hb); echo "exit=$?"`. It prints `exit=0`.
- **Standard input.** Run `target/release/otfccbuild --keep-modified-time -o target/verify/build/stdin.otf < target/verify/build/in.json && target/release/otfccbuild --keep-modified-time target/verify/build/in.json -o target/verify/build/file.otf && cmp target/verify/build/stdin.otf target/verify/build/file.otf; echo "exit=$?"`. It prints `exit=0`.
- **Proof.** Keep the outputs of the spec-check, the `777` line and the two comparisons.

## Gotchas

- Of `build-keep`, only `--keep-average-char-width` has a step. The other
  three are driven the same way: set the value in the JSON, build with
  and without the option, read it back with fontTools.

- Without `--keep-modified-time` every build stamps the current time in
  `head.modified`, so two builds of one JSON differ in a few bytes. Use the
  option whenever two built fonts are compared with `cmp`.
- `-O2` drops glyph names from `post` (`--short-post`). A TrueType font
  built so has no names: look its glyphs up by id, which `draw_glyph.py`
  takes. A CFF font keeps its names in the CFF table.
- A CFF glyph's `references` are drawn into it as contours, since CFF has
  no components. The built font has no reference to find.
- A CFF coordinate or width past ±32767 is written as the nearest number
  that fits, and an advance outside 0..=65535 as 0 or 65535. Each prints a
  `[WARNING]` on stderr that names the numbers, and the exit status is
  still 0.
- fontTools prints `Glyph 'A' has a huge advance width (65535)` on stderr
  for such a font, from `spec-check.py` and `draw_glyph.py` too. That is
  fontTools' remark on the font, not a finding of either script.
