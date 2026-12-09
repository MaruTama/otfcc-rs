---
name: verify
description: Prove that a change to otfcc-rs does what it should by running the real otfccdump and otfccbuild command-line tools on real fonts - comparing their output with master's byte for byte, and checking fonts they wrote with fontTools, HarfBuzz, FreeType and the OpenType Sanitizer. Use after any change to how a font is read, dumped or built, before saying it works, and when asked to verify, confirm or reproduce (確かめて, 検証して, 再現して).
---

# Verifying otfcc-rs

otfcc-rs is two command-line tools. `otfccdump` turns a font into JSON, and
`otfccbuild` turns that JSON into a font. A change is proven here by running
those two on real fonts, the way a user does, and looking at what came out.
`cargo test` passing is not that proof: the tests pin what the tools wrote
the day a checksum was taken.

Three questions, in this order. Each has its own section below.

1. **What did the change alter?** Compare with master over the corpus.
2. **Is the result right?** Ask tools that share no code with otfcc.
3. **Does the feature the change touched still work end to end?** Drive
   it as the map under [`features/`](features/README.md) describes.

All paths are relative to the repository root. Run everything from there.

## Launch

There is no server. Launching is building the tools once and fetching what
the checks need. Nothing here needs a port, and two checkouts can run it
side by side: every output goes under that checkout's `target/`.

```bash
cargo build --release
```

```bash
scripts/fetch-corpus.sh
```

```bash
python3 -m venv target/verify-venv && target/verify-venv/bin/pip install -q fonttools==4.68.0 uharfbuzz==0.57.0 opentype-sanitizer==9.2.0 freetype-py
```

```bash
python3 -m venv target/fontbakery-venv && target/fontbakery-venv/bin/pip install -q fontbakery==1.1.0
```

- The first leaves `target/release/otfccdump` and `target/release/otfccbuild`.
- The second downloads the 25 fonts of `scripts/corpus.txt` into
  `target/corpus` (needs `npm`; about half a minute, nothing on a second
  run) and checks each against the SHA-256 the list gives. The fonts are
  not committed.
- The third is needed only for question 2. `ots` is the module of
  `opentype-sanitizer`, `freetype` of `freetype-py`. The three pinned
  versions are the ones CI installs (`.github/workflows/rust.yml`); keep
  them the same, so that a finding here is a finding there.
- The fourth is Font Bakery, also for question 2 and also pinned as in CI.
  It asks for a newer fontTools than the third pins, hence its own
  environment; `spec-check.py` finds it there and skips its check without it.

Rebuild after every edit. A stale binary answers for the old code, and
nothing in its output says so.

## Doctor

Run this before Launch on a checkout that was verified before: each `ok`
line is a Launch step to skip, and each `FAIL` line names the one to run.

```bash
.claude/skills/verify/scripts/doctor.sh
```

It only reads. It prints one line per check and exits 1 unless
`target/release` holds both tools built after the newest source file, the
Python modules import, and the corpus is there. Run it first, and again
whenever a result surprises you: "the fix changed nothing" is most often a
binary built before the fix.

## Drive

### 1. What did the change alter?

```bash
scripts/compare-builds.sh tests/payload/*.ttf tests/payload/*.otf tests/payload/cffspecial/*.otf target/corpus/*
```

It fetches and builds `origin/master` in a worktree under `target/compare` (several
minutes the first time, then incremental), dumps every font with both
builds, builds master's dump with both, and prints a line for each output
that differs: `DUMP DIFF name`, `BUILD DIFF name`, `EXIT DIFF ...`. Exit
status 0 means nothing differs, 1 that something does, 2 that it could not
compare (a path that is not a file, a build that is missing, a font both
builds fail on, printed as `BOTH FAIL`). The last line gives the counts:
`61 fonts compared, 0 differ, 0 failed in both builds`.

- A change meant to keep behaviour must print no `DIFF` line.
- A change meant to alter it must print exactly the fonts it should alter.
  Then look at what changed in them, table by table, and say it in the PR:

```bash
mkdir -p target/verify/diff && target/compare/target/release/otfccdump --pretty tests/payload/KRName-Regular.otf -o target/verify/diff/old.json && target/release/otfccdump --pretty tests/payload/KRName-Regular.otf -o target/verify/diff/new.json; diff target/verify/diff/old.json target/verify/diff/new.json | head -50
```

  The script keeps no file, so this dumps the font with each build.
  `target/compare/target/release` holds the base the script built last:
  `origin/master`, or the `--base` of the last run. Its first line of
  output names that commit; run the script again if it is not the one
  you mean.
- `--base REV` compares with another revision, for example the commit
  before a fix, to show that the fix is what changed a font.
- Each font is dumped plain and with `--ignore-hints`, and built with
  default options. A change behind another option (`-O2`, `--format v2`,
  `--name-by-hash`) needs that option driven by hand; see the feature map.

### 2. Is the result right?

Two fonts that are the same as master's can both be wrong, and a dump that
builds back to the same bytes can be read and written wrong in the same
way. Ask tools that share no code with otfcc.

```bash
target/verify-venv/bin/python -B scripts/spec-check.py --known scripts/spec-check-known.txt tests/payload/*.ttf tests/payload/*.otf target/corpus/*
```

It dumps and rebuilds each font and checks the rebuilt one: the OpenType
Sanitizer accepts it, fontTools reads every table, the same code points
map to the same glyphs, every glyph draws the same outline with the same
advance and origin, HarfBuzz shapes random strings the same, stored
boxes match the points, and Font Bakery's OpenType profile warns on
nothing it passed in the source font. One line per finding; exit status 1 for a finding
that `--known` does not list.

For one glyph, print how each engine reads it, and compare two fonts with
`diff`:

```bash
target/verify-venv/bin/python -B .claude/skills/verify/scripts/draw_glyph.py FONT GLYPH --engine hb
```

`GLYPH` is a name or a glyph id; `--engine` is `hb` (HarfBuzz), `ft`
(FreeType, unhinted, font units), `fonttools`, or `all`. Know what each
engine does not do before trusting one:

| | applies a CFF FontMatrix | runs charstring arithmetic | reads seac |
| --- | --- | --- | --- |
| FreeType | yes | yes | yes |
| HarfBuzz | no | most (`mul`, `div`, `sqrt`); draws nothing for `cff.add.otf` | yes |
| fontTools | no | `div` only; raises `NotImplementedError` on the others | yes |

The table is what `draw_glyph.py` printed for the fonts under
`tests/payload/cffspecial`. An engine that fails or draws nothing on the
source font cannot judge the rebuilt one; use another.

The engines also order contours differently: for a seac glyph FreeType
draws the accent before the base, HarfBuzz and fontTools the base first.
Compare a font with a font through one engine. Between engines, compare
the set of contours.

For a value rather than an outline (a name string, a Top DICT entry, a
lookup), read it with fontTools from the font otfccbuild wrote and compare
with what the source font or the specification says:
`target/verify-venv/bin/python -c "from fontTools.ttLib import TTFont; ..."`.
For shaping over a whole font, the `opentype-spec-check` skill's
`shape_compare.py` shapes random strings with two fonts.

### 3. Does the feature still work end to end?

Open [`features/README.md`](features/README.md) and run the journey of the
feature the change touched. A proof that drives one convenient command is
incomplete when the map lists others for that feature.

## Evidence

Put what proves the change under `target/verify/<short-name>/` and quote
from it in the PR: the command, the lines that decide, and the counts.

- Run the real tools on a real font. A unit test that calls an internal
  function shows a branch, not the behaviour.
- Capture the action and the result: the command line, its exit status,
  and the output that changed, not only "it passed".
- Check the exit status itself. Output piped through `tail` or silenced
  with `-q` reports the last command of the pipe, not the tool.
- For a fix, show the failure first: the same command on master (or with
  `--base` on the commit before), then on the change. For an input made
  by hand, run the base's tools yourself; after a comparison they are in
  `target/compare/target/release`.
- Name what was not checked. If no corpus font has the construct the change
  is about, say so and say what was used instead (a font made for the
  test, a hand-written JSON).

## Cleanup

Nothing keeps running. `compare-builds.sh` removes its own temporary
directory. Leave `target/verify/` (the evidence), `target/corpus` and
`target/compare` (the next run reuses them). To take back the disk space
of the base build and its worktree:

```bash
git worktree remove --force target/compare/src && rm -rf target/compare
```

Never delete or edit anything under `tests/golden` or `tests/payload` to
make a check pass.

## Helpers

| Script | What it does |
| --- | --- |
| `scripts/compare-builds.sh [--base REV \| --old DIR] [--new DIR] [--work DIR] FONT...` | Compares two builds' dumps and built fonts |
| `scripts/fetch-corpus.sh [DIR]` | Downloads the corpus into `target/corpus` |
| `scripts/spec-check.py [--bin DIR] [--only CHECK] [--known FILE] FONT...` | Checks rebuilt fonts with other tools |
| `.claude/skills/verify/scripts/doctor.sh [PYTHON]` | Says whether the checkout is ready to verify |
| `.claude/skills/verify/scripts/draw_glyph.py FONT GLYPH [--engine ...]` | Prints one glyph as HarfBuzz, FreeType and fontTools read it |

## Keeping this skill true

The feature map goes stale as the tools change: a new option, a warning
that was added, a table that is now written. A PR that changes what a
journey prints updates that journey. For a periodic pass over the whole
map, run `/maintain-verification-skill`.
