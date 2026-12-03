---
extends: shipping
when: Asked to merge or land a pull request on otfcc-rs (マージして).
---

# Landing a PR on otfcc-rs

GitHub refuses GraphQL in a cloud session, so the bundled Shipping playbook
says that nothing lands there. In this repository a PR lands over REST, one
at a time, after the owner says so for that PR.

- **Before** "Resolve the forge, then verify each PR independently before it lands." add: Do not follow Shipping's steps 1 to 6 or its rule that nothing lands in a cloud session. Follow the steps below for each PR, lowest of a stack first, then stop.

1. Read the PR's head SHA, its `mergeable_state` and its check runs: `gh api repos/MaruTama/otfcc-rs/commits/<sha>/check-runs`.
   - `build-test-compare` must be `success`.
   - `spec-check`, `fuzz` and `miri` are advisory in the workflow, but a run of theirs that is not `success` still stops the landing. Find the cause. Go on only if you can show it is not this PR's (red on master too, or a limit hit by a test the PR does not touch) and the owner agrees.
   - A PR that touches no path a workflow watches has no runs; say so instead of calling it green.
   - `mergeable_state` must not be `dirty` or `behind`; if it is, merge the base into the branch and start this step again.
2. Re-read the diff as a reviewer would, unless that was done at this head SHA already, and say what was found.
3. Ask the owner whether to merge this PR, and wait for the answer. An approval given for another PR, or for this PR at an earlier head, does not count. This holds in an unattended run too: stop and wait.
4. Merge by squash, pinned to the head that was checked, with an English subject, since the subject becomes a commit on master: `gh api -X PUT repos/MaruTama/otfcc-rs/pulls/<n>/merge -f merge_method=squash -f sha=<sha> -f commit_title="<English subject> (#<n>)"`.
5. Read the PR back and confirm `merged` is true. Stop watching the PR. For a PR stacked on this one, set its base to `master` and merge `origin/master` into its branch; never rebase or force-push a branch with an open PR.
6. Read the check runs of the new commit on master. The macOS workflow runs only there, never on a PR. If its run was cancelled for lack of a runner, ask the owner to re-run that workflow; it cannot be re-run over the API.
7. Close the issues the PR finished. On an issue it only advanced, comment in Japanese with what is done and what remains.

**Reply:** which PR landed at which SHA, the check runs it landed with, master's runs after it, and what is still open.
