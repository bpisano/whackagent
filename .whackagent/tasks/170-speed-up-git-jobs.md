---
issue: 170
status: to-test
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

stacked on: wa/167-speed-up-round-end @ 749b01a

- Every wa-git job in `scripts/wa-round`: land, take (stack + cascade), close (split resume), publish `--ready`, test-branch (moving fixes), sprint. `agents/wa-git.md` deleted. Spec: reference/round-end.md → Script (782 words).
- Close around split: `round close … --prepare` → `#42 ready to split · HEAD <sha>` → skill runs wa-commit-split → `close --split wa-split/<key>` or `--split-fallback "<reason>"` (steps.md Split 2–3: equal tree → history replaced, else `steps fallback:` tag) → force push + reconcile.
- Conflicts: `close` (rebase/merge) stays in progress (`· in progress`), same call continues after resolve; `take`, `publish`, `test-branch` abort.
- Stacking: `take --stack <blocker>… [--stacked-at <sha>]`, `--unstack <sha>`. Tag always `stacked on <b> @ <sha>`, caller writes `## Implementation`; replaces wa-feedback `restacked @`. Stale remote copy of a force-pushed stacked branch never pulled (cascade test).
- `take` claims: separate claim step gone (wa-feedback step 3).
- Every push → `board reconcile <n>`. pr-check before PR text set (publish, sprint). files take/close never call the board.
- Test branch conflict per git.md → Built: `⚠️ #62 not in — conflicts with #60 (conf.txt)`, exit 0, nothing pushed; hard `stop` only from moving fixes (`⛔ … applies nowhere`). Criterion says "stop with files named" → check.
- Callers: wa-task, wa-code, wa-feedback, wa-validate, wa-autopilot, wa-close (1067 words); steps.md, build.md, how-it-works, README, CLAUDE.md Release line. No migration.
- Wiki `.whackagent/wiki/agents.md:18` still cites wa-git → wiki pass.
- Round 2, `files` PR flow (#129) in wa-round: `pr_flow` = board, or `files` + GitHub origin (`wa_config.on_github`). take: sprint branch pushed to origin, branches read origin-first, no lock. commit/close: task file + backlog dropped. publish: rounds allowed, draft PR, `files-board link-pr <key> <pr>` → `pr:` in main-checkout task file, `files-board reconcile --branch`. close: push, no merge, no `done`, `close.*` ignored. sprint: PR onto base, branch kept. `gh auth status` fails → `stop at auth`. Local flow unchanged.
- `scripts/files-board link-pr` added (pr: written or replaced, main checkout). wa-round imports `wa_config` (config + origin read once, like board-hook).
- Rebase on #167 @ 749b01a: conflicts in round-end.md, wa-close, wa-code, wa-validate; wa-git.md kept deleted, PR flow / local flow wording from #167 kept, every job via `round`. round-end.md at its 800-word budget.

## Review

## Verification

- `scripts/test-wa-round` 25 ✅, 4 runs in a row · `test-wa-build` ✅ · build ✅ 35s (lint-skills, clippy, cargo build)
- `cargo test`: 1 ❌ pre-existing (`sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`)
- Fakes only: `gh issue develop` / `edit` / `set-field` / `depend` in land, `gh pr ready`, sprint PR `--milestone`, PR base edit on unstack; plane path shares github code.
- Round 2: `test-wa-round` 29 ✅ (4 new: files + GitHub origin take, round, close + ready, sprint; fake gh + files-board) · `test-board-hook` 23 ✅ (link-pr) · `test-wa-build` ✅ · lint-skills ✅ · voice-check --ai ✅ · clippy + build ✅
- Not tested: files PR flow `--stack` / `--unstack`, `--blocked`, CONFLICTING rebase on files; real GitHub.
- Not tested: second `--stack` blocker merge, fix landing up a stack chain, files close `--strategy merge` / `pr`, `--delete-branch always` stop on unmerged, test-branch `--delete`.

## Feedback

- Round 2: files PR flow (#129) handled by wa-round; rebased on #167 @ 749b01a.
