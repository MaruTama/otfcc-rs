---
extends: bug-fix
when: A bug in what otfccdump or otfccbuild reads, dumps or writes.
---

# Bug fix in otfcc-rs

The surface is the two command-line tools run on a font. The driver is the
project `verify` skill. Matching the C otfcc is not a goal: where C was
wrong, fix it.

- **After** "Reproduce it yourself on the matching surface via the driver skill" add: The repro is a command line on a font file, with the output that is wrong and what another tool (fontTools, HarfBuzz, FreeType) or the specification says it should be. If no font in `tests/payload` or `target/corpus` has the construct, make the smallest font that does and put it under `tests/payload`. If no issue tracks the bug, file one, in Japanese, over REST as CLAUDE.md shows (`gh issue` does not work in a cloud session).
- **In** "Delegate implementation to a subagent using your configured bug-fix model" change: write the fix yourself, in this checkout, whether or not the focused-fix exception holds; where that exception says the delegate implements the fix, you are the delegate. Delegate only an investigation that spans subsystems. A subagent in its own worktree has no built tools, corpus or Python environment, so it cannot run the `verify` skill.
- **After** "Verify on the same surface." add: Then answer questions 1 and 2 of the `verify` skill. `scripts/compare-builds.sh` over `tests/payload` and the corpus must print a `DIFF` line for exactly the fonts that have the construct; explain every line, and treat one you cannot explain as a second bug. If a golden checksum changes, regenerate it with `UPDATE_GOLDEN=1 cargo test --release --locked -p otfcc-cli --test golden --test log_output` (the dumps, the built fonts and the logged warnings; never the whole workspace, which also rewrites `tests/golden/dll-test.otf` with a new timestamp) and say in the PR which fonts changed and why. Never edit a checksum by hand.
- **Replace** "See the **tdd** skill for the failing-test-first cadence when the bug has a cheap local test path. Skip it when the test would be expensive, integration-heavy, or unclear." with: The failing test always comes first here. Write it under `crates/otfcc-cli/tests/` so that it runs the real tools, run it without the fix, and keep the failing output for the PR. A test that never failed proves nothing.
- **In** "Run **Opening a PR**." change: apply `.agents/playbooks/otfcc-pr.md` to it.
- **Before** "Run **Opening a PR**." add: One behaviour change per PR. Fixes with one purpose share a PR; a second bug found on the way gets its own issue and its own PR. Run `/thermos` on the diff and settle its findings before the PR opens. Do not run `/deslop` or `/no-comments`: CODE_STYLE.md holds the comment rules, and a `// SAFETY:` comment is required by a lint.
