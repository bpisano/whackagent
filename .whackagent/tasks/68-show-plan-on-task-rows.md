---
issue: 68
status: to-close
wiki: [[tui]]
note: Split from #67. Proto: [[protos/agent-plan]] · https://claude.ai/artifact/PVS8S4CJPiWVS3DTwQEbfW
created: 2026-12-07
---

## Context / Decisions

- proto: [[protos/agent-plan]] · https://claude.ai/artifact/PVS8S4CJPiWVS3DTwQEbfW. Settled: placement "ligne de tâche", bar `▰▱`, done steps "dernière seule", expanded on "sélection".
- Reads the Plan files written by #67: `<git-common-dir>/whackagent/plan-<key>.json`. Format from `scripts/wa-plan`.
- Watched like the board stamp: a change shows within a second.
- Task row: mini bar `▰▰▱▱ 3/4` before the PR column. One cell per step, new glyphs (user's call: shows the step count better than `Progress`'s `███░░░`). `Progress` and the autopilot bar stay as they are.
- Over 10 steps → count only (`7/12`).
- Selected row expands under it: last done step (dim, crossed out), current step. Marker: `▸` running, `?` (question color) session waits for an answer, `‖` interrupted.
- Shown when the row runs on this machine (spinner) or is interrupted (`‖`). Held elsewhere (`⊗`), no lock, or no file → nothing. Interrupted → frozen, shows where it stopped.
- Layers: `sources/` reads the file, `domain/` holds the Plan (steps, current), `domain_components/task_row.rs` draws it.
- Agents panel unchanged.

## Acceptance criteria

- Running task with a 4-step plan, step 3 current → row shows `▰▰▱▱ 3/4`.
- Same row selected → under it: step 2 crossed out and dim, `▸` step 3.
- Session asks a question → marker `?` in question color.
- Session dies, lock kept (`‖`) → bar and steps stay, marker `‖`.
- Lock released, or held on another machine → no bar, no steps.
- `wa-plan step` run in a shell → row updates within a second.
- 12-step plan → `7/12`, no cells.
- No plan file → row unchanged from today.
- Snapshot tests cover: running, question, interrupted, over 10 steps, unselected.
- Build command green (lint-skills, clippy, release build) + tests.

## Implementation

stacked on: wa/67-add-plan-helper-to-coding-skills @ b4d39e8

- `domain/plan.rs` (new): `Plan { steps, current }`, pure logic: position, cells (none past 10), current step, last done.
- `sources/plan_file.rs` (new): reads `<root>/.git/whackagent/plan-*.json` → `TaskKey` via `TaskKey::from_stem`. Missing folder, bad JSON, `current` out of range, no steps → skipped.
- `Task.plan`, `Task.asking` (serde default). `Mark::shows_plan()` = Working | Interrupted.
- `sync/project_sync.rs`: attaches plan only when mark shows it; `asking` when the task's session status is Question.
- `sync/collector.rs`: watches `.git/whackagent` shallow; plan change → reread.
- `task_row.rs`: `▰▱` cells + `n/total` before PR (count only past 10). Selected row unfolds last done step (dim, crossed out) + current with `▸` / `?` (Question tone) / `‖`. `TaskRow::height`; `task_list.rs` uses it.
- `Row::crossed_out()`, `styles::DONE_STEP`, glyphs `PLAN_DONE` `PLAN_LEFT` `PLAN_CURRENT`.
- README: one line on the TUI paragraph.
- Calls: bar Running tone while working, Dim when interrupted; count always Dim. `?` on Question only, not Blocked.
- Known: near the bottom edge, unfolded lines may clip until scroll (viewport keeps cursor's first line).
- Plan folder = `<main checkout>/.git/whackagent` (same assumption as board stamp), no new rev-parse.
- build ✅ (lint-skills, clippy, release) · tests ✅ (566 + 12 + 1). 6 new snapshots, none changed. 2 `sync::worker` tests flaked once under load, green alone + final run.

## Review

### validation · 2026-12-07

- at: 394bc2d
- round 1: 🟡 collector.rs:261 [correctness] TUI created .git/whackagent in every tracked repo → fixed (autofix)
- round 2: ✅ review clean · LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓

## Verification

manual validation — not run by agent (`verify.mode: off`). "Updates within a second" covered by watch mapping test, not driven.

## Feedback
