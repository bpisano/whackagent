---
issue: 152
status: todo
wiki:
note: git worktree add leaves submodules empty; first build red in commit-split and screenshot base worktrees, ~5 min lost per close.
created: 2026-12-10
---

## Context / Decisions

> wa-worktree-seed seed: git worktree add leaves submodules empty (FitnessPark Commons_iOS → swiftgen phase fails; first build red in commit-split and screenshot before-worktree, ~5 min lost per close). Clone from main checkout's submodule, fallback git submodule update --init.

- `scripts/wa-worktree-seed seed` fills every submodule of the worktree, recursive, after the `worktree.share` clones. Runs even when `worktree.share` is empty.
- Source: local clone from the main checkout's submodule, at the commit the worktree's tree points to (may differ from the main checkout's).
- Commit missing locally → fetch from the submodule's remote (`git submodule update --init`).
- Never writes to the shared `.git/config`: URLs passed with `-c`. The main checkout stays untouched.
- Submodule already filled in the worktree → skipped.
- Failure → warning on stderr, the build still runs (same as the Seed rule today).
- Covered in `scripts/test-wa-worktree-seed`.

## Acceptance criteria

- Repo with a submodule: after `seed`, the worktree's submodule holds the files of the commit its tree points to.
- Submodule commit only on the remote → fetched, submodule filled.
- No network, commit present locally → filled, no fetch.
- `git -C <main checkout> config --list` unchanged after `seed`.
- Nested submodule → filled too.
- Submodule already filled → left as is.
- `scripts/test-wa-worktree-seed` green.

## Implementation

## Review

## Verification

## Feedback
