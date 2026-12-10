---
issue: 170
status: todo
wiki:
note: wa-git never decides. Land, take with stack, close minus split, test-branch as scripts.
created: 2026-12-10
---

## Context / Decisions

- `wa-git` takes no decision: a dirty tree or a conflict already comes back as `stop`. Every job moves to `scripts/wa-round`, then `agents/wa-git.md` is removed.
- Jobs added on top of #167 (`commit`, `publish`, `take`):
  - `land`: develop the branch from the sprint branch (else `branch.base`), task file committed alone `Grill #<n> <title>` from a temp worktree, pushed, fields set, `board reconcile <n>`.
  - `take` with stack: blocker branch, `stacked on:` line, close cascade. Conflict → `rebase --abort`, `stop`.
  - `close`: commit, rebase + rebuild, push, land per `close.strategy`, cleanup. Split (`commit.steps: on`) stays the `wa-commit-split` agent, called by the skill between two script calls.
  - `test-branch`: merge the branches, rebuild. Conflict → `stop`, files named.
  - `sprint`: sprint branch create and land.
- Same one-line returns as today. Every push followed by `board reconcile <n>`: pushes from a subagent left 6 cards in `grilling` while writing these tasks.
- Handles cases cleanly, as in #167. `scripts/test-wa-round` covers every job.
- Builds on #167.

## Acceptance criteria

- `/wa-task` on a `board` project lands the task with no agent spawned; card in `todo`, lock released.
- `/wa-close` on a `board` task: commit, rebase, push, PR landed, worktree removed, no `wa-git` agent spawned.
- `/wa-close` with `commit.steps: on` → `wa-commit-split` runs, the rest by script.
- `/wa-autopilot` on a task blocked by another → stacked branch, `stacked on:` line, same as today.
- Test branch with a conflict → `stop` with files named, nothing pushed.
- `agents/wa-git.md` gone; no skill or reference cites it; `lint-skills` green; `scripts/test-wa-round` green.

## Implementation

## Review

## Verification

## Feedback
