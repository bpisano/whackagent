---
issue: 152
status: to-test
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

- `seed()` ends with `fill_submodules(worktree, root)`: runs even with empty `worktree.share`. Submodules from the worktree's `.gitmodules`; skipped when filled (`<path>/.git`) or outside the repo.
- Source order:
  - main checkout's submodule initialized → `git -c protocol.file.allow=always -c submodule.<name>.url=<main/path> submodule update -- <path>`, then clone's `origin` reset to the real remote.
  - update fails (commit missing) → again with `-c submodule.<name>.url=<remote>` → fetch.
  - main submodule not initialized → `-c submodule.<name>.active=true`, URL from `.gitmodules`.
- Nested → recursion, `seeded <prefix/path>`.
- `submodule update` with `-c` only: main `config --list` unchanged (checked); gitdir under `.git/worktrees/<wt>/modules/`.
- Failure → `wa-worktree-seed: submodule <path> not filled: <git stderr>`, exit 0, leftover gitfile removed.
- `protocol.file.allow=always` only for the main-checkout clone; remote fetch keeps user git settings.
- `reference/build.md` Seed bullet, script docstring.

## Review

## Verification

- `scripts/test-wa-worktree-seed` 16/16 ✅, each submodule case checks main `config --list` unchanged: main fill + nested, already filled, offline (no warning), commit only on remote (fetched), remote unreachable (warning, exit 0, no half clone), main submodule deinit'd.
- Mutation: fill call removed → 10 checks ❌.
- build ✅ · `cargo test` 823 ✅, 1 ❌ pre-existing (`sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`).

## Feedback
