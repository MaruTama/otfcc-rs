#!/usr/bin/env bash
# Download the fonts scripts/corpus.txt lists.
#
# Usage: fetch-corpus.sh [DIR]
#
# Each font is taken from its npm package (needs `npm` and `tar`) and put in
# DIR (default: target/corpus) under its own file name. A font already there
# is kept, so a second run downloads nothing. Exits 1 if a font could not be
# fetched.
set -u
here=$(cd "$(dirname "$0")" && pwd)
dir=${1:-"$here/../target/corpus"}
mkdir -p "$dir" || exit 1
dir=$(cd "$dir" && pwd)
tmp=$(mktemp -d) || exit 1
trap 'rm -rf "$tmp"' EXIT
failed=0
while read -r package file; do
  case $package in '' | '#'*) continue ;; esac
  name=$(basename "$file")
  [ -s "$dir/$name" ] && continue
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
done <"$here/corpus.txt"
echo "$(find "$dir" -maxdepth 1 -type f | wc -l | tr -d ' ') fonts in $dir"
exit $failed
