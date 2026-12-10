---
issue: 167
status: todo
wiki:
note: Script the simple wa-git jobs; start wa-pr-writer during the commit.
created: 2026-12-10
---

## Context / Decisions

- `scripts/wa-round commit|publish|take` replaces the simple `wa-git` jobs, same one-line return (`#42 pushed · PR #140 · mergeable`, `stop: …`).
- `commit`: task file + round paths, message from title + type.
- `publish`: fetch + pull, PR back to draft when ready, first round creates the draft PR + `link-pr`, later rounds edit it.
- `CONFLICTING` with a clean rebase: rebuild via `scripts/wa-build`, `push --force-with-lease` (own task branch). Real conflict → `stop`, files named.
- `publish` runs `pr-check` itself before creating or editing the PR (the `pr-guard` hook only sees `wa-round publish`): red → `stop` with the ❌ lines. Runs `board reconcile <n>` after the push (the post-tool hook won't see the push).
- `take`: lock + branch + worktree, no stack.
- `wa-git` agent kept for: stacking, close, test-branch, grill landing.
- `round-end.md`: `wa-pr-writer` launched in the same message as `commit` (it reads the diff against base, not the commit).
- Handles cases cleanly: dirty tree, no upstream, push rejected → fetch + rebase + retry once, lock exit 3/4, missing `gh` scope, PR missing on a later round.
- Builds on #166 (`scripts/wa-build`).
- `scripts/test-wa-round` like the other test scripts.

## Acceptance criteria

- Round end on a `board` task: commit, draft PR created or updated, card moves, no `wa-git` agent spawned.
- Bad PR body → `publish` stops with the pr-check ❌ lines, PR untouched.
- After `publish`, the card leaves `Coding` without waiting for the next session.
- Base moved, no conflict → rebased, rebuilt, force-pushed. Real conflict → `stop` with files named.
- `take` on a `todo` task → locked, branch and worktree created, same return as `wa-git` take.
- `scripts/test-wa-round` green; `lint-skills` green.

## Implementation

## Review

## Verification

## Feedback
