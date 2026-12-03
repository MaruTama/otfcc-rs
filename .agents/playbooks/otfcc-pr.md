---
extends: opening-a-pr
when: Opening a pull request on otfcc-rs, as a task of its own or as the last step of any other playbook.
---

# Opening a PR on otfcc-rs

- **Replace** "Title: `type(scope): subject`, naming a real symbol when one carries the change." with: Title and body are in Japanese; commit messages, code and comments are in English. The title says what changes for someone who uses the tools.
- **Replace** "Body: a one-minute briefing under 40 lines with these `##` headings in order, dropping empty ones: `## Why`, `## What changed`, `## Scope`, `## Tradeoffs` (only rejected alternatives a reviewer would otherwise ask about), `## Blast Radius`, `## Verification`." with: Body: these `##` headings in order, dropping empty ones: `## 起きていたこと`, `## 直したこと`, `## 確認`, `## 残る点`. Under 確認 give the commands that were run and the numbers they printed (fonts compared, fonts that differ, the failing test's output before the fix). Under 残る点 name what was not checked. Link the issue with `Fixes #n` only when the PR finishes it.
- **Replace** "Without one, use `gh pr create` without `--draft`, or `origin pr create --status open` when Origin's CLI resolves the repository." with: `gh pr create` does not work in a cloud session (GitHub refuses GraphQL there). Write the body to a file and open the PR over REST: `gh api -X POST repos/MaruTama/otfcc-rs/pulls -f title="<題>" -f head=<branch> -f base=master -F body=@<file>`.
- **In** "Run `/deslop` over the diff before commit." change: do not run `/deslop` or `/no-comments` here. CODE_STYLE.md holds the comment rules, and a `// SAFETY:` comment is required by a lint.
- **In** "Work from a git worktree off trunk" change: in a cloud session work on a branch off `origin/master` in the one checkout; the trunk is `master`, not `main`.
- **After** "Opening a PR does not start a babysit." add: A subagent that opens a PR follows this file too: put the title and heading rules in its brief, since the plugin's own worker rules name the English form. After opening, subscribe to the PR's activity and report CI when it finishes. Opening a PR is not leave to merge it: landing is the `otfcc-landing` playbook.
