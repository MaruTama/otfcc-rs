---
extends:
when: Asked to merge or land a pull request on otfcc-rs (マージして).
---

# Landing a PR on otfcc-rs

GitHub refuses GraphQL in a cloud session, so the bundled Shipping playbook
stops at merge-ready there. This playbook lands one PR over REST.

1. Read the PR's head SHA and its check runs: `gh api repos/MaruTama/otfcc-rs/commits/<sha>/check-runs`. Every run must be `completed` with `success`. A PR that touches no path a workflow watches has no runs; say so instead of calling it green. The PR's `mergeable_state` must not be `dirty` or `behind`; if it is, merge the base into the branch and start this step again. If the macOS run was cancelled for lack of a runner, ask the owner to re-run that workflow and wait.
2. Re-read the diff as a reviewer would, unless that was done at this head SHA already, and say what was found.
3. Ask the owner whether to merge this PR, and wait for the answer. An approval given for another PR, or for this PR at an earlier head, does not count.
4. Merge by squash, pinned to the head that was checked: `gh api -X PUT repos/MaruTama/otfcc-rs/pulls/<n>/merge -f merge_method=squash -f sha=<sha>`.
5. Read the PR back and confirm `merged` is true. For a PR stacked on this one, set its base to `master` and merge `origin/master` into its branch; never rebase or force-push a branch with an open PR.
6. Close the issues the PR finished. On an issue it only advanced, comment in Japanese with what is done and what remains.

**Reply:** which PR landed at which SHA, the check runs it landed with, and what is still open.
