# otfcc-rs verification map

What a user does with otfcc-rs, and how to prove each still works. Read
this index, then the file of the feature the change touched.

| Feature | File | Commands |
| --- | --- | --- |
| Dump a font to JSON | [dump.md](dump.md) | `otfccdump` |
| Build a font from JSON | [build.md](build.md) | `otfccbuild` |
| Dump and build again | [round-trip.md](round-trip.md) | both |
| Dump to a directory, one file per glyph | [split-dump.md](split-dump.md) | `otfccdump --format v2`, `otfccbuild DIR` |

## Baseline

- `.claude/skills/verify/scripts/doctor.sh` exits 0.
- Commands run from the repository root, with the tools at
  `target/release/`.
- Outputs go under `target/verify/<short-name>/`. Create it first; the
  tools do not create parent directories.
- `PY` below stands for `target/verify-venv/bin/python -B`.

## Driving conventions

- Every command is literal. Keep the options as written.
- Both tools print warnings on stderr and still exit 0. Read stderr; a
  warning that a table or a record was dropped is a result.
- A journey ends by reading the output with another tool, not with the
  exit status alone.
- If a font lacks what a journey needs, the journey reports that and stops.
  Do not swap in an easier font to make it pass.

## Proof and skip reporting

- A journey passes when every step printed what its file says. Quote the
  lines that decide, with the exit statuses.
- A step that could not run is reported as not run, with the reason (no
  font has the construct, a module is missing). It is never left out and
  never counted as passed.
- A step that printed something else is a finding, even when the change
  under test seems unrelated. Find out whether the tool or the file is
  wrong; if the file, correct it in the same PR.

## What a feature file holds

Each file has four parts: `Sub-features` (the names used in reports),
`How to get to it (user POV)` (what a person types),
`Driving it with the command line` (literal commands and what each
prints), and `Gotchas` (what misleads). A sub-feature with no step of its
own says so under `Gotchas`.

The tools are also built as a library (`otfccdll`, tested by
`tests/dll_abi.rs`). This map covers the command line only.

## Fonts that have what

| Need | Font |
| --- | --- |
| TrueType outlines, hinting, many lookups | `tests/payload/iosevka-r.ttf` |
| CFF, name-keyed, many subroutines | `tests/payload/Cormorant-Medium.otf`, `tests/payload/WorkSans-Regular.otf` |
| CFF, CID-keyed | `tests/payload/KRName-Regular.otf`, `tests/payload/FDArrayTest257.otf` |
| Variable (fvar, gvar) | `tests/payload/gvar-test.ttf` |
| COLR/CPAL, SVG | `tests/payload/BungeeColor-Regular_colr_Windows.ttf`, `tests/payload/Reinebow-SVGinOT.ttf` |
| VTT sources (TSI tables) | `tests/payload/vtt.ttf` |
| Complex scripts (Arabic, Indic, ...) | `target/corpus/*` |
| One CFF construct each (seac, a slanted FontMatrix, predefined charsets, arithmetic operators) | `tests/payload/cffspecial/*.otf` |
