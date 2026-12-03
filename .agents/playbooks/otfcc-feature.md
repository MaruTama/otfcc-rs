---
extends: feature
when: Support for a table, format or option that otfcc-rs does not read or write yet.
---

# Feature in otfcc-rs

- **Before** "Trace the affected subsystem." add: Read the specification first, with the `opentype-spec-check` skill, and write down the sections the work rests on. Find at least one real font that uses the construct; a feature no font exercises cannot be proven.
- **After** "`architect` for the shape." add: The shape includes the JSON. A person reads and edits the dump, so name the keys in words, keep text as text (not base64) wherever it can round-trip, and leave a field out when it holds its default. A dump from before the change must still build.
- **In** "Delegate code-writing to a subagent using your configured feature model" change: write the code yourself, in this checkout, unless the work splits into parts that share no file. This overrides the step's own "Mandatory": the review separation it asks for comes from `/thermos` below. A subagent in its own worktree has no built tools, corpus or Python environment, so it cannot run the `verify` skill.
- **After** "Verify on the matching surface." add: Answer all three questions of the `verify` skill. Old fonts must not change (`scripts/compare-builds.sh` prints no `DIFF` line for a font without the construct), and for fonts with it another tool must read the same values from the rebuilt font as from the source font. If the feature is something a user reaches by a new option or a new kind of input, add its file to `.claude/skills/verify/features/`.
- **In** "Run **Opening a PR**." change: apply `.agents/playbooks/otfcc-pr.md` to it.
- **Before** "Run **Opening a PR**." add: Run `/thermos` on the diff and settle its findings before the PR opens. Do not run `/deslop` or `/no-comments`: CODE_STYLE.md holds the comment rules, and a `// SAFETY:` comment is required by a lint. If a golden checksum changes, regenerate it with `UPDATE_GOLDEN=1 cargo test --release --locked -p otfcc-cli --test golden --test log_output` and say in the PR which fonts changed and why. What the feature still leaves out goes into its issue, not only into the PR.
