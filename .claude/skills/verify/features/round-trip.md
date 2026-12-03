# Dump and build again

A font dumped and built without editing should be, to its user, the font
it was: the same characters, glyphs, metrics and layout. This is what most
people run otfcc for, with an edit in the middle.

## Sub-features

- `round-trip-same` the rebuilt font behaves as the source font does.
- `round-trip-stable` dumping the rebuilt font and building again changes
  nothing more: the second and third fonts are the same bytes.

## How to get to it (user POV)

- `otfccdump font.ttf -o font.json`, edit `font.json`, `otfccbuild font.json -o font.ttf`
- `otfccdump font.ttf | otfccbuild -o new.ttf`

## Driving it with the command line

Preconditions: the baseline of [README.md](README.md); `mkdir -p target/verify/round-trip`.

- **Check against the source.** Run `PY scripts/spec-check.py --known scripts/spec-check-known.txt tests/payload/*.ttf tests/payload/*.otf target/corpus/*; echo "exit=$?"`. The last line reads `<n> fonts, 0 new findings, <k> known, <s> checks skipped`, and it prints `exit=0`. Every line above it that does not end in `(known)` is a finding to explain.
- **Check stability.** For a font the change touches (set `F` to it; here it is KRName): `F=tests/payload/KRName-Regular.otf; D=target/verify/round-trip; target/release/otfccdump $F -o $D/1.json && target/release/otfccbuild --keep-modified-time $D/1.json -o $D/1.otf && target/release/otfccdump $D/1.otf -o $D/2.json && target/release/otfccbuild --keep-modified-time $D/2.json -o $D/2.otf && target/release/otfccdump $D/2.otf -o $D/3.json && cmp $D/2.json $D/3.json && target/release/otfccbuild --keep-modified-time $D/3.json -o $D/3.otf && cmp $D/2.otf $D/3.otf; echo "exit=$?"`. It prints `exit=0`.
- **Proof.** Keep the spec-check output and the `exit=0` of the stability run.

## Gotchas

- The first dump and the second may differ where the source font says
  something otfcc normalizes (a stored box that was wrong, a table it
  rewrites in another format). Stability is claimed from the second dump
  on, which is why the journey compares 2 with 3.
- `spec-check.py` counts the checks it could not run under `checks
  skipped`. A full run over the payload and the corpus skips about ten,
  each for something the font lacks. Hundreds skipped means a Python
  module did not import; run the doctor.
- A variable font is rebuilt as its default instance: `fvar` is dumped but
  no variation table is written (issues #653, #654). `spec-check.py` does
  not report this, because it compares the default instance. For
  `tests/payload/gvar-test.ttf`, list the tables of the rebuilt font with
  fontTools to see that `fvar`, `gvar`, `HVAR` and `STAT` are gone.
- `scripts/spec-check-known.txt` lists findings that are already tracked;
  it is empty now. A line that says a known finding is `no longer found`
  asks for the list to be updated, in the PR that fixed it.
