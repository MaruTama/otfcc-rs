# Dump a font to JSON

`otfccdump` reads a TrueType or CFF font and writes one JSON document a
person can read and edit.

## Sub-features

- `dump-file` writes the JSON to the file given by `-o`.
- `dump-stdout` writes it to standard output when `-o` is absent.
- `dump-pretty` indents it (`--pretty`).
- `dump-options` changes what is written: `--ignore-hints`,
  `--ignore-glyph-order`, `--name-by-gid`, `--name-by-hash`,
  `--glyph-name-prefix`, `--decimal-cmap`, `--hex-cmap`.
- `dump-ttc` picks one font of a collection (`-n`).

## How to get to it (user POV)

- `otfccdump font.ttf -o font.json`
- `otfccdump --pretty font.otf > font.json`

## Driving it with the command line

Preconditions: the baseline of [README.md](README.md); `mkdir -p target/verify/dump`.

- **Dump.** Run `target/release/otfccdump tests/payload/iosevka-r.ttf -o target/verify/dump/iosevka.json; echo "exit=$?"`. It prints `exit=0`.
- **It is JSON, and UTF-8.** Run `PY -c "import json; d = json.load(open('target/verify/dump/iosevka.json', encoding='utf-8')); print(sorted(d)); print(len(d['glyf']))"`. It prints the table names, among them `cmap`, `glyf`, `glyph_order`, `head`, `name`, and the glyph count.
- **It says what the font says.** Compare a value with fontTools' reading of the font: `PY -c "from fontTools.ttLib import TTFont; f = TTFont('tests/payload/iosevka-r.ttf'); print(len(f.getGlyphOrder()), f['head'].unitsPerEm, f['hmtx']['A'])"`. The glyph count matches, `head.unitsPerEm` matches, and the advance of `A` matches `glyf.A.advanceWidth` in the dump.
- **Standard output.** Run `target/release/otfccdump tests/payload/KRName-Regular.otf | cmp - <(target/release/otfccdump tests/payload/KRName-Regular.otf -o /dev/stdout); echo "exit=$?"`. It prints `exit=0`.
- **Proof.** Keep `target/verify/dump/iosevka.json` and the outputs of the two `PY` commands.

## Gotchas

- A table otfcc does not know is left out of the dump without a warning
  (`STAT`, `BASE`, `kern`, `MATH`, ...; issue #656). Its absence from the JSON is
  not evidence that the font lacks it.
- CFF glyph names of a CID-keyed font are `CID<n>`, not fontTools'
  `cid<nnnnn>`. Compare such fonts by glyph id, through `glyph_order`.
- `--name-by-hash` and `--ignore-glyph-order` change glyph names and
  order; a comparison by name with the source font no longer holds.
- Name strings of Mac Roman records and the CFF Top DICT strings are
  dumped as UTF-8 text; other legacy encodings are base64.
