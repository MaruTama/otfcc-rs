---
extends: refactoring
when: A change to the structure of otfcc-rs that must leave every dump and every built font as it is.
---

# Refactoring in otfcc-rs

- **In** "write a characterization test, snapshot, or equivalence harness that captures current behavior before any structure moves" change: the pin already exists. It is the golden checksums (`cargo test --release -p otfcc-cli --test golden`) and `scripts/compare-builds.sh` against `origin/master`. Run both before the first edit, so that a difference later is the refactoring's.
- **Replace** "For larger reshapes, run an equivalence check: a script that diffs old-vs-new outputs, a recorded baseline replayed against the new code, or a smoke run on the matching surface via the relevant driver skill." with: For every refactoring, run `scripts/compare-builds.sh tests/payload/*.ttf tests/payload/*.otf tests/payload/cffspecial/*.otf target/corpus/*` and quote its last line in the PR. It must print no `DIFF` line and no golden checksum may change. If one does, the change is not a refactoring: take that part out and route it to Bug fix or Feature.
