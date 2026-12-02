---
extends: feature
when: Support for a table, format or option that otfcc-rs does not read or write yet.
---

# Feature in otfcc-rs

- **Before** "Trace the affected subsystem." add: Read the specification first, with the `opentype-spec-check` skill, and write down the sections the work rests on. Find at least one real font that uses the construct; a feature no font exercises cannot be proven.
- **After** "`architect` for the shape." add: The shape includes the JSON. A person reads and edits the dump, so name the keys in words, keep text as text (not base64) wherever it can round-trip, and leave a field out when it holds its default. A dump from before the change must still build.
- **After** "Verify on the matching surface." add: Answer all three questions of the `verify` skill. Old fonts must not change (`scripts/compare-builds.sh` prints no `DIFF` line for a font without the construct), and for fonts with it another tool must read the same values from the rebuilt font as from the source font. If the feature is something a user reaches by a new option or a new kind of input, add its file to `.claude/skills/verify/features/`.
- **Before** "Run **Opening a PR**." add: Run `/thermos` on the diff and settle its findings before the PR opens. What the feature still leaves out goes into its issue, not only into the PR.
