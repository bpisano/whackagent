---
issue: 76
status: to-close
wiki: [[tui]]
note: Split with #77 (cached notice after r)
created: 2026-12-07
---

## Context / Decisions

> Bug: agent running on french-map (#510 in progress, PR #543), nothing in the agents panel. Also 'r' to refresh seems to do nothing while 'données en cache' stays.

- Session was listed, shown `○` idle: Claude writes `status: "shell"` in `~/.claude/sessions/<pid>.json` while a long command runs (`xcodebuild`).
- `status_of` (`tui/src/sources/sessions.rs`) knows only `busy` → Running, `waiting` → Question. Rest → Idle.
- Decision: any status other than `idle`, `waiting` or empty → Running. Future Claude statuses show as running: worst case one spinner too many, never a hidden agent.
- Empty / missing status (old session files) → Idle, as today.
- Refresh part split to #77: `r` does reset TTLs, a source still fails, unknown which.

## Acceptance criteria

- Session file with `"status":"shell"` → agents panel row shows the running spinner, sorted with running sessions, not `○`.
- Same with any unknown status (e.g. `"compacting"`) → running.
- `"idle"` → `○` idle; `""` or no `status` field → idle; `"waiting"` → question: unchanged.
- Unit tests in `sessions.rs` cover `shell`, an unknown status, and empty.

## Implementation

- `status_of` (`tui/src/sources/sessions.rs`): `waiting` → question, `idle` or empty → idle, any other status (`busy`, `shell`, `compacting`…) → running. Transcript question / `BLOCKED` checks keep priority.
- Missing `status` field arrives as `""` (`#[serde(default)]`) → idle.
- Tests: `a_session_running_a_shell_command_runs`, `a_session_with_an_unknown_status_runs`, `a_session_without_a_status_is_idle` (empty + missing field), `a_waiting_session_asks_a_question`.
- Proof: lint-skills + clippy `-D warnings` + release build green; `cargo test` 576 passed.
- Note: `sync::worker::tests::a_delivery_pushed_while_closed_shows_from_its_branch` failed once in a full run, passed 3/3 alone and on rerun: flaky, unrelated.

## Review

### validation · 2026-12-07

- at: 43ee4f8
- round 1: 🟡 sessions.rs:563 [style] two cases in one test → fixed (autofix)
- round 2: ✅ review clean · LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓

## Verification

manual validation — not run by agent (verify.mode: off)

## Feedback
