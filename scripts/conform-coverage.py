#!/usr/bin/env python3
"""Check otfcc-conform's citations and count what the rules cover.

Every rule of otfcc-conform quotes the document it comes from. This script
fetches each chapter a rule cites and

  1. fails when a rule's quote is not in the chapter, so that a rule cannot
     cite words the document does not have, and
  2. counts, for each chapter, the sentences that state a requirement and
     how many of them hold a rule's quote.

A sentence states a requirement when it has one of: must, shall, should,
required, "set to", reserved. Many such sentences are not about what a font
file holds, and no rule can check those. crates/otfcc-conform/coverage/ has
a file for each chapter that has been read through, one line for each such
sentence: the first 12 hex digits of the SHA-256 of the sentence, why no
rule checks it, and its first words. The reasons are

  reader     it says what a program that reads the font does
  prose      it explains or gives an example, and asks for nothing
  judgment   it asks for something only a person can judge
  elsewhere  a rule checks it and quotes another sentence
  outside    it is about something other than the bytes of one font: a file
             name, a font collection, what a vendor does

A sentence that is neither quoted nor listed is open: a rule may be owed. A
listed sentence that is no longer in the chapter fails the run, because the
chapter has changed.

Usage: conform-coverage.py [--bin DIR] [--list] SPEC_DIR [CHAPTER...]

SPEC_DIR holds the chapters as text; one that is missing is fetched with
.claude/skills/opentype-spec-check/scripts/fetch_spec.py. CHAPTER adds
chapters no rule cites yet (`os2`, `glyf`), to see what they ask for.
`--list` prints the sentences no rule quotes.
"""

import argparse
import hashlib
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FETCH = os.path.join(ROOT, ".claude", "skills", "opentype-spec-check", "scripts", "fetch_spec.py")
LEDGER = os.path.join(ROOT, "crates", "otfcc-conform", "coverage")
REASONS = ("reader", "prose", "judgment", "elsewhere", "outside")
REQUIREMENT = re.compile(r"\b(must|shall|should|required|set to|reserved)\b", re.IGNORECASE)


def squeeze(text):
    """`text` with every run of white space as one space."""
    return " ".join(text.split())


def digest(sentence):
    return hashlib.sha256(sentence.encode()).hexdigest()[:12]


def ledger(chapter):
    """The sentences of `chapter` no rule can check: digest -> reason."""
    path = os.path.join(LEDGER, chapter.replace(":", "-") + ".txt")
    listed = {}
    if os.path.exists(path):
        with open(path, encoding="utf-8") as lines:
            for line in lines:
                if line.strip() and not line.startswith("#"):
                    key, reason = line.split()[:2]
                    if reason not in REASONS:
                        raise SystemExit(f"{path}: unknown reason {reason}")
                    listed[key] = reason
    return listed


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
    missing = stale = total = quoted_total = open_total = 0
    for chapter in [*quotes, *(c for c in args.chapters if c not in quotes)]:
        text = chapter_text(args.spec_dir, chapter)
        whole = squeeze(text)
        rules = quotes.get(chapter, [])
        for rule, quote in rules:
            if quote not in whole:
                print(f"{rule}: the quote is not in {chapter}: {quote}")
                missing += 1
        asked = list(dict.fromkeys(sentences(text)))
        listed = ledger(chapter)
        for key in sorted(set(listed) - {digest(s) for s in asked}):
            print(f"{chapter}: the listed sentence {key} is not in the chapter")
            stale += 1
        unquoted = [s for s in asked if not any(quote in s or s in quote for _, quote in rules)]
        open_ = [s for s in unquoted if digest(s) not in listed]
        quoted = len(asked) - len(unquoted)
        total += len(asked)
        quoted_total += quoted
        open_total += len(open_)
        print(
            f"{chapter}: {len(rules)} rules; of {len(asked)} requirement sentences, {quoted} quoted, "
            f"{len(unquoted) - len(open_)} not checkable, {len(open_)} open"
        )
        if args.list:
            for sentence in open_:
                print(f"    {digest(sentence)} {sentence[:200]}")
    print(
        f"{sum(map(len, quotes.values()))} rules, {missing} quotes not found, {stale} stale listings; "
        f"of {total} sentences, {quoted_total} quoted, {total - quoted_total - open_total} not checkable, "
        f"{open_total} open"
    )
    return 1 if missing or stale else 0


if __name__ == "__main__":
    sys.exit(main())
