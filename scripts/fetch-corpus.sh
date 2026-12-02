#!/usr/bin/env bash
# Download the fonts scripts/corpus.txt lists.
#
# Usage: fetch-corpus.sh [DIR]
#
# Each font is taken from its npm package (needs `npm`, `tar` and `sha256sum`
# or `shasum`) and put in DIR (default: target/corpus) under its own file
# name. A font already there is kept, so a second run downloads nothing.
# Every font, fetched now or before, must have the SHA-256 corpus.txt gives:
# a comparison over other bytes than the ones named is not the comparison
# that was asked for. Exits 1 if a font could not be fetched or does not
# match.
set -u
here=$(cd "$(dirname "$0")" && pwd)
dir=${1:-"$here/../target/corpus"}
mkdir -p "$dir" || exit 1
dir=$(cd "$dir" && pwd)
tmp=$(mktemp -d) || exit 1
trap 'rm -rf "$tmp"' EXIT
failed=0
sha256() {
  if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d ' ' -f 1
}
while read -r package file want; do
  case $package in '' | '#'*) continue ;; esac
  name=$(basename "$file")
  if [ ! -s "$dir/$name" ]; then
    if tarball=$(cd "$tmp" && npm pack --silent "$package" 2>/dev/null | tail -n 1) &&
      [ -n "$tarball" ] &&
      tar -xzf "$tmp/$tarball" -C "$tmp" "package/$file" 2>/dev/null &&
      mv "$tmp/package/$file" "$dir/$name"; then
      echo "fetched $name"
    else
      echo "FAILED $package $file" >&2
      failed=1
    fi
    rm -rf "$tmp/package" "$tmp"/*.tgz
  fi
  if [ -s "$dir/$name" ]; then
    got=$(sha256 "$dir/$name")
    if [ "$got" != "$want" ]; then
      echo "MISMATCH $name: SHA-256 is $got, corpus.txt says ${want:-nothing}" >&2
      failed=1
    fi
  fi
done <"$here/corpus.txt"
echo "$(find "$dir" -maxdepth 1 -type f | wc -l | tr -d ' ') fonts in $dir"
exit $failed
