# Dump to a directory, one file per glyph

`otfccdump --format v2` writes a directory instead of one file:
`font.json` with everything but the glyphs, and one JSON file per glyph
under `glyf/`. `otfccbuild` builds from the directory. It exists so that a
glyph can be edited and reviewed as a small file.

## Sub-features

- `split-write` writes the directory given by `-o`.
- `split-read` builds from a directory given in place of a JSON file.
- `split-names` gives every glyph a file name that is safe on every file
  system (case-insensitive ones, Windows device names such as `con`).

## How to get to it (user POV)

- `otfccdump --format v2 font.ttf -o font.dump/`
- `otfccbuild font.dump/ -o font.ttf`

## Driving it with the command line

Preconditions: the baseline of [README.md](README.md); `rm -rf target/verify/split && mkdir -p target/verify/split`.

- **Dump both ways.** Run `target/release/otfccdump tests/payload/iosevka-r.ttf -o target/verify/split/v1.json && target/release/otfccdump --format v2 tests/payload/iosevka-r.ttf -o target/verify/split/v2; echo "exit=$?"`. It prints `exit=0`.
- **One file per glyph.** Run `ls target/verify/split/v2/glyf | wc -l` and `PY -c "import json; print(len(json.load(open('target/verify/split/v1.json', encoding='utf-8'))['glyf']))"`. The two numbers are equal.
- **The index names every file.** Run `PY -c "import json, os; d = json.load(open('target/verify/split/v2/font.json', encoding='utf-8')); print(all(os.path.isfile('target/verify/split/v2/' + f) for f in d['glyf'].values()), len(d['glyf']))"`. It prints `True` and the same number.
- **File names are safe.** Run `PY -c "import json; d = json.load(open('target/verify/split/v2/font.json', encoding='utf-8')); print(d['glyf']['A'], d['glyf']['a'], len(set(v.lower() for v in d['glyf'].values())) == len(d['glyf']))"`. It prints `glyf/A_.json glyf/a.json True`: `A` and `a` get different files, and no two names differ by case alone.
- **Both build the same font.** Run `target/release/otfccbuild --keep-modified-time target/verify/split/v1.json -o target/verify/split/v1.ttf && target/release/otfccbuild --keep-modified-time target/verify/split/v2 -o target/verify/split/v2.ttf && cmp target/verify/split/v1.ttf target/verify/split/v2.ttf; echo "exit=$?"`. It prints `exit=0`.
- **Proof.** Keep the two counts, the `True` line and the `exit=0` of the comparison.

## Gotchas

- `otfccdump --format v2` refuses an output directory that exists and is
  not empty (exit status 1). Remove it first, as the preconditions do.
- A glyph's file name is not its name: upper-case letters get a `_`
  after them, unsafe characters become `_`, and a Windows device name gets
  a `_` in front. The glyph's real name is the key in `font.json`.
- Points are `[x, y]` arrays in v2 (`[x, y, 0]` off the curve), not the
  `{"x": ..., "y": ..., "on": ...}` objects of v1. A script written for
  one does not read the other.
- `otfccbuild` refuses a directory whose `font.json` names a file outside
  `glyf/`, the same file twice, or more glyphs than a font can have.
