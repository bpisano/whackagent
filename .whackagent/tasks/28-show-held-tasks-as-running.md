---
issue: 28
status: to-close
wiki: [[tui]]
note: Grilled 2026-12-03. Seen during /wa-close: claim --keep-state leaves the task to-test / to-close, row shows ✓.
created: 2026-12-03
---

## Context / Decisions

- A task whose lock is held on this machine shows the running spinner in place of its state glyph, whatever its state (`to-test`, `to-close`…), like a `coding` task. Row stays in its section.
- Lock released → state glyph back. Held elsewhere → `⊗` as today (#29 adds owner and age).
- Source: the lock already resolved per task (`Holder::is_on`, `task.mark`), no new data.

## Acceptance criteria

- `claim 16 coding --keep-state` on a `to-close` task from this machine: its row spins within a second, in the same section; `release` → its glyph is back.
- A `to-test` task claimed by another machine shows `⊗`, never the spinner.
- Snapshot of a held `to-close` row; `cargo test` / clippy green.

## Implementation

stacked on: wa/13-add-multi-select-actions

- `domain/session_target.rs`: new `Mark::Working`, set by `resolve` when the lock is held on this machine (`Hold::Here`), whatever the state. `Interrupted` still wins when the session here ended. Held elsewhere unchanged (⊗).
- `domain/task.rs`: `Task::is_in_progress()` (grilling, coding or `Working`).
- `domain_components/state_badge.rs`: `Working` → running spinner.
- `app.rs`: `is_animating` uses `is_in_progress`.
- Snapshot: held `to-close` row spins in its section.
- Behavior: while held here, `Working` replaces `Unpushed` (↑); ↑ back after release.
- Build, clippy -D warnings, cargo test green (495 + 12 + 1).

## Review

round validation (2026-12-03, at /wa-close) · lenses style ✓ elegance ✓ structure ✓ correctness ✓ · clean after 1 autofix round
- fixed 🟡 style: `is_animating` doc line past 100 columns → wrapped

## Verification

round 1: manual validation — not run by agent · run: yours

## Feedback
