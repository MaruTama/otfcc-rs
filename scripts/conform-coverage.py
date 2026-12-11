#!/usr/bin/env python3
"""Check otfcc-conform's citations and count what the rules cover.

Every rule of otfcc-conform quotes the document it comes from. This script
fetches each chapter a rule cites and

  1. fails when a rule's quote is not in the chapter, so that a rule cannot
     cite words the document does not have, and
  2. counts, for each chapter, the sentences that state a requirement and
     how many of them hold a rule's quote.

A sentence states a requirement when it has one of: must, shall, should,
required, "set to", reserved. Many such sentences are about what a program
reading the font does, not about the font, and no rule can check those: the
count is a list of what is left to read, not a score to bring to 100%.

Usage: conform-coverage.py [--bin DIR] [--list] SPEC_DIR [CHAPTER...]

SPEC_DIR holds the chapters as text; one that is missing is fetched with
.claude/skills/opentype-spec-check/scripts/fetch_spec.py. CHAPTER adds
chapters no rule cites yet (`os2`, `glyf`), to see what they ask for.
`--list` prints the sentences no rule quotes.
"""

import argparse
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FETCH = os.path.join(ROOT, ".claude", "skills", "opentype-spec-check", "scripts", "fetch_spec.py")
REQUIREMENT = re.compile(r"\b(must|shall|should|required|set to|reserved)\b", re.IGNORECASE)


def squeeze(text):
    """`text` with every run of white space as one space."""
    return " ".join(text.split())


def chapter_text(spec_dir, chapter):
    path = os.path.join(spec_dir, chapter.replace(":", "-") + ".txt")
    if not os.path.exists(path):
        subprocess.run([sys.executable, FETCH, spec_dir, chapter], check=True, stdout=subprocess.DEVNULL)
    with open(path, encoding="utf-8") as text:
        return text.read()


def sentences(text):
    """The sentences of `text` that state a requirement.

    A line of the text is a paragraph or a table row. Text taken from a PDF
    has its paragraphs split over lines, so those are joined first.
    """
    if "\n\n\n" in text:  # from a PDF
        text = "\n".join(squeeze(block) for block in re.split(r"\n\s*\n", text))
    found = []
    for line in text.splitlines():
        for sentence in re.split(r"(?<=[.:;])\s+", line):
            if REQUIREMENT.search(sentence):
                found.append(squeeze(sentence))
    return found


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("spec_dir", metavar="SPEC_DIR")
    parser.add_argument("chapters", nargs="*", metavar="CHAPTER")
    parser.add_argument("--bin", default="target/release", help="where otfcc-conform is")
    parser.add_argument("--list", action="store_true", help="print the sentences no rule quotes")
    args = parser.parse_args()

    listed = subprocess.run(
        [os.path.join(args.bin, "otfcc-conform"), "--rules-tsv"], check=True, capture_output=True, text=True
    )
    quotes = {}
    for line in listed.stdout.splitlines():
        rule, _level, _document, chapter, _section, quote = line.split("\t")
        quotes.setdefault(chapter, []).append((rule, squeeze(quote)))

    os.makedirs(args.spec_dir, exist_ok=True)
    missing = total = covered_total = 0
    for chapter in [*quotes, *(c for c in args.chapters if c not in quotes)]:
        text = chapter_text(args.spec_dir, chapter)
        whole = squeeze(text)
        rules = quotes.get(chapter, [])
        for rule, quote in rules:
            if quote not in whole:
                print(f"{rule}: the quote is not in {chapter}: {quote}")
                missing += 1
        asked = sentences(text)
        open_ = [s for s in asked if not any(quote in s or s in quote for _, quote in rules)]
        covered = len(asked) - len(open_)
        total += len(asked)
        covered_total += covered
        print(f"{chapter}: {len(rules)} rules, {covered} of {len(asked)} requirement sentences quoted")
        if args.list:
            for sentence in open_:
                print(f"    {sentence[:200]}")
    print(f"{sum(map(len, quotes.values()))} rules, {missing} quotes not found, {covered_total} of {total} sentences quoted")
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main())
