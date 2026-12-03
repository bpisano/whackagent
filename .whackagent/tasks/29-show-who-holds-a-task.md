---
issue: 29
status: to-close
wiki: [[tui]]
note: Grilled 2026-12-03. From #14 review: owner + age and orphan release never rendered.
created: 2026-12-03
---

## Context / Decisions

- Held by another machine: `⊗`, then dim before the PR column `<machine> · <age>` (`alice-mbp · 2 h`). Age = since the claim.
- Orphan (board helper `claims` says `stale`): `⊗` in the danger tone and `abandonnée · <machine> · <age>`.
- `R` on an orphan row → confirm field "Libérer #12 ?" → `release <n> <state> --reason "released from the TUI"` through the board helper, then refresh. `R` elsewhere does nothing. Footer shows `R libérer` only on an orphan row.
- Ages: `min`, `h`, `j`, short.

## Acceptance criteria

- A task claimed 2 h ago by `alice-mbp`: row shows `⊗` and `alice-mbp · 2 h` before its PR.
- A stale claim: danger `⊗` and `abandonnée · alice-mbp · 3 j`.
- `R` on that row, confirm → claim released on the board, row back to its state glyph after refresh; `R` on a non-orphan row: nothing.
- Snapshots for held and orphan rows; `cargo test` / clippy green.

## Implementation

stacked on: wa/28-show-held-tasks-as-running

- `domain/lock.rs`: `LockPhase::name`, `Holder::age(now)`.
- `sources/board_script.rs`: `release <n> <phase> --reason "released from the TUI"` (phase = lock phase, no `--reset-to`: card stays).
- `actions`: `Action::Release { task, phase }`, refresh after.
- `app/field.rs`: `Purpose::Release`, confirm with no typed text.
- `screens/board.rs` + `footer.rs`: `R` on an orphan row of a board project → "Libérer #12 ?"; footer `R libérer` only there.
- `domain_components/state_badge.rs`: `ORPHAN` (⊗ danger). `task_row.rs`: dim `<machine> · <age>` between blockers and PR, `abandonnée · …` when orphan; ages `min` / `h` / `j`.
- `screens/help.rs`: legend row split (held / abandonnée, R).
- Deviation: orphan = claim older than 24 h (existing `Mark::Orphan`), not `claims` `stale` (which also counts last push). No `claims` call per sync.
- Age read from the clock at render (no I/O).
- Build, clippy -D warnings, cargo test (506 + 12 + 1), fmt green.

## Review

round validation (2026-12-03, at /wa-close) · lenses style ✓ elegance ✓ structure ✓ correctness ✓ · clean after 2 autofix rounds
- fixed 🟡 correctness: fresh-lock test used a task with no lock → `locked_by_alice(Mark::Held)` helper
- fixed 🟡 style: `Holder::age` doc said "none" for a future claim → "zero"
- fixed 🟡 elegance: unreachable Release arm in footer `label` → builds "Libérer #n ?" in one place
- fixed 🟡 elegance: Release check duplicated `Purpose::is_confirm` → uses it

## Verification

round 1: manual validation — not run by agent · run: yours

## Feedback
