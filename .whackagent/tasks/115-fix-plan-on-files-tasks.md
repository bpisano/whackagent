---
issue: 115
status: to-close
wiki: [[tui]]
note: seen on FitnessPark (files backend): wa-plan set/step/clear run, nothing on the board
created: 2026-12-08
---

## Context / Decisions

> Plan invisible sur les tâches du backend files. La TUI n'affiche le plan que si la ligne a une marque Working/Asking/Blocked/Interrupted (tui/src/sync/project_sync.rs:364), marque qui vient de hold() (tui/src/domain/session_target.rs:198) et exige task.lock. tui/src/sources/files.rs ne remplit jamais lock (en files, lock = statut, reference/tasks.md:36) → aucune marque → plan jamais affiché.

- Cause: plan shown only behind a mark (`Mark::shows_plan`). Marks come from `hold()`, which needs `task.lock`. The files source never sets `lock`, so files tasks never get a mark, so never a plan.
- Fix lives in `tui/src/sync/project_sync.rs`, where `task.plan` is set in `rebuild`. `project.backend` is known there.
- Files backend: plan shown when its file exists and the task is `coding`. No mark needed.
- `coding` only: `/wa-code`, `/wa-feedback`, `/wa-autopilot` write plans, all in `coding`. A plan on `to-test` is always stale.
- After a crash, the task stays `coding` with its plan: the last plan stays shown. Accepted, the next round rewrites or clears it.
- Board backends (`github`, `plane`): mark filter unchanged.
- Out of scope: marks (Working, Asking…) for files tasks. Files source keeps no lock.

## Acceptance criteria

- Files backend, task `coding` with a plan file → its row shows the plan.
- Files backend, task `to-test` with a leftover plan file → no plan shown.
- Files backend, task `coding` without plan file → no plan, row unchanged.
- Github backend, task held elsewhere with a plan file → no plan (existing test `a_task_held_elsewhere_shows_no_plan` stays green).
- Unit test in `project_sync.rs` covers the first two cases.

## Implementation

- `tui/src/sync/project_sync.rs` `rebuild`: plan shown per backend. Files → task `coding`. Github / Plane → mark `shows_plan`, unchanged.
- Test helper `claimed_by` sets backend Github: its tests ran under default Files before.
- Tests: `a_task_file_in_coding_shows_its_plan`, `a_task_file_to_test_shows_no_leftover_plan`, `a_task_file_in_coding_without_plan_shows_none`.
- Build + clippy green. Tests 799 ✅, 1 ❌ `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`: fails on base too, unrelated.
- Autopilot 2026-12-08.

## Review

- round validation (2026-12-08, base origin/main @ 56c4440, head 645ad56): ✅ clean. LENSES style ✓ elegance ✓ structure ✓ correctness ✓. clippy, rustfmt on file, `cargo test project_sync` 16 ✅.

## Verification

manual validation — not run by agent (verify.mode off)

## Feedback
