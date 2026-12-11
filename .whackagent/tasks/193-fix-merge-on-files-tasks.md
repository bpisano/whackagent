---
issue: 193
status: to-close
wiki: [[tui]]
note: j'ai un bug, lorsque je selectionne des task prête à merger, ça me propose pas de merger. Ça ne fait que close
created: 2026-12-11
---

## Context / Decisions

> j'ai un bug, lorsque je selectionne des task prête à merger, ça me propose pas de merger. Ça ne fait que close

- Seen on a `files` project under PR flow (GitHub origin): rows `6 Créer un circuit` PR #1514, `5 Réordonner séance avec circuits` PR #1522 show the PR badge, but ⇥ launches `/wa-close 6,5` instead of asking `Merger PR #1514 puis #1522 ?`.
- Cause: `NextStep::of` (`tui/src/domain/next_step.rs`) merges only when `backend.has_board()`. `files` → `false` → the task goes to close.
- Fix: a `to-close` task with an open, non-draft PR (`Task::has_pr_to_merge`) merges on any backend. A `files` task only has a PR under PR flow, so no extra check.
- `merge_all` (`tui/src/actions.rs`) stays as is: it goes through `gh`, not the board script. Check that set-aside and stacked PRs still work with slug keys (`TaskKey::from_stem`).
- `backend` parameter of `NextStep::of` unused after the fix → drop it.
- Thread panel unchanged: it drops merges on purpose (`without_merges`).

## Acceptance criteria

- `files` project, two `to-close` tasks with open ready PRs picked → ⇥ asks `Merger PR #… puis #… ?`, no `/wa-close`.
- Same, confirmed → both PRs merged with a merge commit, in stack order.
- `files` project, `to-close` task with no PR or a draft PR → ⇥ still launches `/wa-close`.
- `github` project → unchanged: ready PR merges, `to-test` goes to `/wa-close`.
- Mixed pick on `files` (one `to-test`, one ready PR) → prompt lists `/wa-close` then the merge.

## Implementation

- `NextStep::of` (`tui/src/domain/next_step.rs`): `has_board()` guard dropped, `backend` param removed. to-close + open non-draft PR merges on any backend.
- Callers updated: `screens/board.rs`, `app.rs`, `actions.rs` tests, `tests/render.rs`.
- Tests: open PR merges, draft PR / no PR → close, to-test + ready PR → close then merge, slug-keyed stack keeps blocker first. Board test pick now merges #195.
- Snapshots: files fixture footer `⇥ close` → `⇥ merger`.
- `merge_all` / `set_aside.rs` unchanged: gh only, `from_stem` gives slug keys, covered by slug stack test.
- Proof: clippy `-D warnings` + release build green. Tests 826/827: `sync::worker::sibling_branch_copies_and_a_merged_task_file_change_no_task` fails, also fails on base (pre-existing).

## Review

### validation · 2026-12-11

- clean. LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓

## Verification

manual validation — not run by agent

## Feedback
