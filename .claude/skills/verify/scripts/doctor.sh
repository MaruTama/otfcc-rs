#!/usr/bin/env bash
# Is this checkout ready to be verified? Reads only; changes nothing.
#
# Usage: doctor.sh [PYTHON]
#
# Checks that target/release holds otfccdump and otfccbuild built after the
# newest source file, that PYTHON (default: target/verify-venv/bin/python)
# has the modules the cross-checks use, and that the corpus is fetched.
# Prints one line per check and exits 1 if a required one fails.
set -u
root=$(cd "$(dirname "$0")/../../../.." && pwd)
python=${1:-"$root/target/verify-venv/bin/python"}
failed=0
# Only files cargo compiles into the tools: any other file would stay newer
# than the binary however often it is rebuilt.
newest=$(find "$root/src" "$root/crates" "$root/Cargo.toml" "$root/Cargo.lock" -type f \
  \( -name '*.rs' -o -name 'Cargo.toml' -o -name 'Cargo.lock' \) \
  -not -path '*/tests/*' -newer "$root/target/release/otfccdump" 2>/dev/null | head -n 1)
for tool in otfccdump otfccbuild; do
  if [ ! -x "$root/target/release/$tool" ]; then
    echo "FAIL  no target/release/$tool: run \`cargo build --release\`"
    failed=1
  fi
done
if [ $failed -eq 0 ] && [ -n "$newest" ]; then
  echo "FAIL  ${newest#"$root/"} is newer than target/release/otfccdump: run \`cargo build --release\`"
  failed=1
elif [ $failed -eq 0 ]; then
  echo "ok    target/release is built from the sources as they are ($(git -C "$root" rev-parse --short HEAD)$(git -C "$root" diff --quiet || echo ', with local changes'))"
fi
if [ -x "$python" ]; then
  for module in fontTools uharfbuzz freetype ots; do
    if "$python" -c "import $module" 2>/dev/null; then
      echo "ok    python module $module"
    else
      echo "FAIL  python module $module is missing in $python"
      failed=1
    fi
  done
else
  echo "FAIL  no $python: see Launch in SKILL.md"
  failed=1
fi
if [ -x "${FONTBAKERY:-$root/target/fontbakery-venv/bin/fontbakery}" ] || command -v fontbakery >/dev/null; then
  echo "ok    fontbakery"
else
  echo "FAIL  no fontbakery: see Launch in SKILL.md"
  failed=1
fi
count=$(find "$root/target/corpus" -maxdepth 1 -type f 2>/dev/null | wc -l | tr -d ' ')
wanted=$(grep -c '^@' "$root/scripts/corpus.txt")
if [ "$count" -ge "$wanted" ]; then
  echo "ok    corpus: $count fonts in target/corpus"
else
  echo "FAIL  corpus: $count of $wanted fonts in target/corpus: run scripts/fetch-corpus.sh"
  failed=1
fi
exit $failed
