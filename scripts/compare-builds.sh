#!/usr/bin/env bash
# Compare what two builds of otfcc write, byte for byte.
#
# Usage: compare-builds.sh [--base REV | --old DIR] [--new DIR] [--work DIR] FONT...
#
# Each FONT is dumped by both builds (with and without --ignore-hints), and
# the old build's dump is built into a font by both. A line is printed for
# every dump or built font that differs:
#
#   DUMP DIFF name      the two builds dump the font differently
#   BUILD DIFF name     the two builds build the old dump differently
#   EXIT DIFF ...       one build failed where the other did not
#   BOTH FAIL ...       both builds failed alike, so nothing was compared
#
# A change that is meant to keep behaviour must print none. A change that is
# meant to alter it prints the fonts it alters, which the PR then names.
#
#   --base REV   build REV (default: origin/master, fetched first) in a
#                worktree under target/compare and take it for the old build
#   --old DIR    take the old build's otfccdump and otfccbuild from DIR
#   --new DIR    the new build's (default: target/release; run
#                `cargo build --release` first)
#   --work DIR   where the dumps and fonts go (default: a temporary directory,
#                removed at the end)
#
# Typical run, over the payloads and the corpus of scripts/fetch-corpus.sh:
#
#   scripts/compare-builds.sh tests/payload/*.ttf tests/payload/*.otf \
#       tests/payload/cffspecial/*.otf target/corpus/*
#
# Exits 0 when nothing differs, 1 when something does, and 2 when it could
# not compare: a FONT that is not a file, a build that is missing, a step
# both builds fail. Neither a missing FONT nor one that no build can read is
# skipped, so neither can pass for "no difference".
set -u
root=$(cd "$(dirname "$0")/.." && pwd)
base=origin/master old='' new="$root/target/release" work=''
while [ $# -gt 0 ]; do
  case $1 in
    --base) base=$2; shift 2 ;;
    --old) old=$2; shift 2 ;;
    --new) new=$2; shift 2 ;;
    --work) work=$2; shift 2 ;;
    -h | --help) sed -n '2,/^set -u/p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 0 ;;
    --) shift; break ;;
    -*) echo "unknown option $1" >&2; exit 2 ;;
    *) break ;;
  esac
done
if [ $# -eq 0 ]; then
  echo "no FONT given; see --help" >&2
  exit 2
fi
for font in "$@"; do
  if [ ! -f "$font" ]; then
    echo "MISSING INPUT $font" >&2
    exit 2
  fi
done
if [ -z "$old" ]; then
  src="$root/target/compare/src"
  # A stale origin/master would report master's own later changes as this
  # change's. Offline, the copy at hand is used and said to be.
  if [ "$base" = origin/master ]; then
    git -C "$root" fetch --quiet origin master 2>/dev/null ||
      echo "could not fetch origin/master; comparing with the copy at hand" >&2
  fi
  rev=$(git -C "$root" rev-parse --verify --quiet "$base^{commit}") || {
    echo "$base is not a commit" >&2
    exit 2
  }
  if [ ! -d "$src" ]; then
    git -C "$root" worktree add --quiet --detach "$src" "$rev" || exit 2
  else
    git -C "$src" checkout --quiet --detach "$rev" || exit 2
  fi
  echo "building $base (${rev:0:8})" >&2
  (cd "$src" && CARGO_TARGET_DIR="$root/target/compare/target" cargo build --release --quiet) || exit 2
  old="$root/target/compare/target/release"
fi
for dir in "$old" "$new"; do
  for tool in otfccdump otfccbuild; do
    if [ ! -x "$dir/$tool" ]; then
      echo "no $tool in $dir" >&2
      exit 2
    fi
  done
done
if [ -z "$work" ]; then
  work=$(mktemp -d) || exit 2
  trap 'rm -rf "$work"' EXIT
else
  mkdir -p "$work" || exit 2
fi
# A font that makes a build hang is a finding, not a reason to wait forever.
limit() { if command -v timeout >/dev/null; then timeout 300 "$@"; else "$@"; fi; }
differing=0 failing=0 n=0
for font in "$@"; do
  n=$((n + 1))
  name=$(basename "$font")
  for hints in '' --ignore-hints; do
    tag="$n-$name$hints"
    limit "$old/otfccdump" $hints "$font" -o "$work/$tag.old.json" >/dev/null 2>&1
    old_status=$?
    limit "$new/otfccdump" $hints "$font" -o "$work/$tag.new.json" >/dev/null 2>&1
    new_status=$?
    if [ $old_status -ne $new_status ]; then
      echo "EXIT DIFF dump $name$hints: $old_status became $new_status"
      differing=$((differing + 1))
    elif [ $old_status -ne 0 ]; then
      echo "BOTH FAIL dump $name$hints: exit status $old_status"
      failing=$((failing + 1))
    fi
    if [ -f "$work/$tag.old.json" ] || [ -f "$work/$tag.new.json" ]; then
      if ! cmp -s "$work/$tag.old.json" "$work/$tag.new.json"; then
        echo "DUMP DIFF $name$hints"
        differing=$((differing + 1))
      fi
    fi
    if [ -f "$work/$tag.old.json" ]; then
      limit "$old/otfccbuild" --keep-modified-time "$work/$tag.old.json" -o "$work/$tag.old.bin" >/dev/null 2>&1
      old_status=$?
      limit "$new/otfccbuild" --keep-modified-time "$work/$tag.old.json" -o "$work/$tag.new.bin" >/dev/null 2>&1
      new_status=$?
      if [ $old_status -ne $new_status ]; then
        echo "EXIT DIFF build $name$hints: $old_status became $new_status"
        differing=$((differing + 1))
      elif [ $old_status -ne 0 ]; then
        echo "BOTH FAIL build $name$hints: exit status $old_status"
        failing=$((failing + 1))
      elif ! cmp -s "$work/$tag.old.bin" "$work/$tag.new.bin"; then
        echo "BUILD DIFF $name$hints"
        differing=$((differing + 1))
      fi
    fi
    rm -f "$work/$tag".*
  done
done
echo "$n fonts compared, $differing differ, $failing failed in both builds"
if [ $differing -ne 0 ]; then exit 1; fi
if [ $failing -ne 0 ]; then exit 2; fi
exit 0
