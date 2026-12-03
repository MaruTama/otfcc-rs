---
extends: opening-a-pr
when: Opening a pull request on otfcc-rs.
---

# Opening a PR on otfcc-rs

- **Replace** "Title: `type(scope): subject`, naming a real symbol when one carries the change." with: Title and body are in Japanese; commit messages, code and comments are in English. The title says what changes for someone who uses the tools.
- **Replace** "Body: a one-minute briefing under 40 lines with these `##` headings in order, dropping empty ones: `## Why`, `## What changed`, `## Scope`, `## Tradeoffs` (only rejected alternatives a reviewer would otherwise ask about), `## Blast Radius`, `## Verification`." with: Body: these `##` headings in order, dropping empty ones: `## 起きていたこと`, `## 直したこと`, `## 確認`, `## 残る点`. Under 確認 give the commands that were run and the numbers they printed (fonts compared, fonts that differ, the failing test's output before the fix). Under 残る点 name what was not checked. Link the issue with `Fixes #n` only when the PR finishes it.
- **After** "Opening a PR does not start a babysit." add: After opening, subscribe to the PR's activity and report CI when it finishes. Opening a PR is not leave to merge it: landing is the `otfcc-landing` playbook.
