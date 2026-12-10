---
issue: 129
status: to-close
wiki: [[architecture]], [[skills]], [[scripts-and-hooks]]
note: FitnessPark (files + close.strategy pr): /wa-close opens the PR then sets done at once, task never seen finished.
created: 2026-12-09
---

## Context / Decisions

> Si il y a un projet git sur le projet relié à github, ça doit toujours passer par une PR même si les taches sont gerées avec les files. Sur fitness park, lorsque je fais un close il passe la tache en done et je la vois jamais terminée. Pour moi ça doit être géré tout pareil que le board sur github, juste on stocke les taches dans des fichiers

- **Scope: full lifecycle parity with `board`, storage stays files.** New concept **PR flow** = `board`, or `files` + GitHub origin.
- **Detection**: `git remote get-url origin` on `github.com` → PR flow. No config key: "always" means not switchable.
  - `gh` missing / unauthenticated in a GitHub repo → stop with `! gh auth login`, like board. Never fall back to `nothing`.
  - Non-GitHub repos → current `files` flow, `close.strategy` unchanged.
- **Under PR flow, files backend:**
  - `branch.per_task` forced true.
  - Every round ends commit + push of the code (`commit.auto_commit_after_validation` ignored, as board).
  - First coding round opens a draft PR (`--base` per **git → Stacking** / sprint branch / `branch.base`), writes `pr: <n>` in the task file. Later rounds rewrite the body, `gh pr ready --undo` if needed (store-github → Rounds, shared).
  - `/wa-close` = *Board landing* path: rebase if needed, split, push, PR ready. Task stays `to-close`. `close.strategy` / `close.target` ignored. Sprint → task PRs onto the sprint branch, sprint PR onto `branch.base` at the end.
  - `/wa-close` never sets `done`.
  - No locks, no issue: backlog order and task files stay the truth.
- **State lives locally**, as today: backlog + task files where `paths:` puts them (committed or gitignored, FitnessPark ignores `.whackagent/`). Task file never committed on the task branch for this flow. New optional field `pr: <n>`.
- **Reconcile**: new `scripts/files-board reconcile`. `board-hook` stops skipping `files` (only when origin is GitHub), calls it after `git push`, `gh pr merge|close`, session start. For each task with `pr:` and not `done`/`canceled`: PR merged → `done` + backlog line moved; closed unmerged → `todo`. Same log as board (`reconcile.log`).
- **wa-setup**: GitHub repo → don't ask `close.strategy` / `per_task`.
- **Migration `1.2 · PR flow for files`** (`/wa-update`), re-run safe:
  - Detect: `files`, GitHub origin, task without `pr:` whose branch `<prefix><slug>` has a PR (`gh pr list --head … --state all`).
  - Apply: write `pr:`; merged → `done`; open → `to-close`; closed unmerged → `todo`.
  - `to-test` / `to-close` without a PR → nothing: next round pushes and opens the draft PR (like board "No PR (pre-0.13)").
- Rules move: PR-flow behavior out of `store-github.md` / `board`-only branches into a shared place (tasks or git), cited by both stores. One rule, one place.
- README: behavior change documented.

## Acceptance criteria

- `files` project with GitHub origin, `/wa-code <id>` round ends → branch pushed, draft PR open, task file has `pr: <n>`.
- Later `/wa-code` / `/wa-feedback` round → same PR, body rewritten, no second PR.
- `/wa-close <id>` → PR marked ready, task shows `to-close` on `/wa-board`, never `done`, even with `close.strategy: nothing` or `merge` in config.
- `gh pr merge <n>` (or web merge, then new session) → task `done`, backlog line under Done.
- PR closed unmerged → task back to `todo`.
- `files` project with non-GitHub origin (or none) → `/wa-close` follows `close.strategy` as today, sets `done`.
- GitHub origin, `gh` unauthenticated → `/wa-code` stops with `! gh auth login`, nothing pushed.
- `/wa-update` on FitnessPark-like project: `done` task whose branch PR is open → `to-close` + `pr:`; merged → stays `done` + `pr:`; second run changes nothing.
- `/wa-setup` in a GitHub `files` repo doesn't ask `close.strategy` or `per_task`.
- `scripts/lint-skills` green; `scripts/test-board-hook` covers files reconcile (merged → done, closed → todo, non-GitHub origin → no-op).

## Implementation

- New `reference/pr-flow.md`: PR flow = `board`, or `files` + GitHub origin. Sections When, Forced, Rounds, Files, Reconcile. `store-github` Rounds moved there; stores, `tasks`, `git`, `pr` cite it.
- Skills on PR flow / local flow: `wa-code`, `wa-feedback`, `wa-validate`, `wa-autopilot`, `wa-close` (Board landing path, never `done`), `wa-setup` (step 6 skipped in PR flow), `wa-update`, `wa-board`.
- Draft PR opened by the first round with no PR (covers `to-test` / `to-close` without one).
- `files` PR flow: task file never committed on the task branch, stays in the main checkout.
- New `scripts/files-board reconcile`: `gh pr view` per task with `pr:`. Merged → `done`, closed → `todo` + `pr:` dropped (next round opens a new PR), backlog line moved. Unreadable PR → logged, sweep goes on, exit 1. Reads config from the main checkout.
- `board-hook` reconciles `files` when origin is on github.com. Config parsing shared in new `scripts/wa_config.py` (used by `files-board`, `board-hook`, `wa-clean`).
- Migration `1.2-pr-flow-files.md`, `templates/config.md`, `templates/task.md` (`pr:`), README, CLAUDE.md reference list.
- TUI untouched: `next_step.rs:76` offers "merge PR" only on `has_board()`; a `files` PR-flow task in `to-close` won't get it. Follow-up candidate.
- Check: migration sends a `done` task whose PR closed unmerged back to `todo` (per spec).

build ✅ (lint-skills, clippy, release build) · tests ✅ test-board-hook (5 new files cases), test-wa-clean · cargo test: 1 pre-existing failure `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task` (fails on untouched tree too)

## Review

### validation · 2026-12-09
LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓
- 🔴 files-board — closed PR kept `pr:`, re-coded task bounced to `todo` → `pr:` dropped, test added · fixed
- 🟠 migration 1.2 — closed unmerged wrote `pr:` → `todo` alone · fixed
- 🟠 wa-close Board landing — committed task file in `files` PR flow → kept in main checkout · fixed
- 🟠 wa-board — sprint PR offer gated on `board` → PR flow · fixed
- 🟡 wa-close — cited missing **store → Other** → **pr-flow** · fixed
- 🟡 files-board — one unreadable PR stopped sweep → log + continue · fixed
- 🟡 wa-code — pull wording · fixed
- 🟡 files-board — tuple indexing → `Task` NamedTuple · fixed
- 🟡 glossary — `Local flow` row missing · fixed
- 🟡 files-board — stale `pr:` drop on `todo` moved line → drop only · fixed
- 🟡 test-board-hook — BSD `sed -i ''` → printf · fixed
✅ review clean · reviewed tree: autofix round 2

## Verification

manual validation — not run by agent (verify.mode: off)

## Feedback
