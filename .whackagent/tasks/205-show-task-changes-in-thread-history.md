---
issue: 205
status: todo
wiki:
note: "Split from #203. Proto validated 2026-12-11: https://claude.ai/artifact/XP24BB1bP3VqsLh27EoFrL (views Thread and Tous les cas). Blocked by #201 (one history entry per command run)."
created: 2026-12-12
---

## Context / Decisions

- History part of the approved "Inbox question" proto (v11), minus the questions (#203). Code: `tui/src/screens/thread_history.rs`, `tui/src/domain/thread_history.rs`.
- Builds on #201: one entry per command run.
- Entry icon = state, not kind (today `session_row` picks it from the command and `SessionKind`):
  - `?` purple, blinking: the session waits on an answer (`SessionStatus::Question`).
  - `✗` red: blocked (`SessionStatus::Blocked`), and a held PR.
  - `⠹` spinner: running.
  - `✓`: finished. A session's past command runs are always `✓`; only its last run takes the live status, `Idle` → `✓`.
  - Merged PR → `✓` (decided in grill, not `⑂`: one icon system).
- No time on entries.
- Task lines keep `#n` and titles aligned:
  - Created in this entry (no `from` state) → green text on soft green background, `+` at the right end, no state badges.
  - Canceled in this entry (`to` = canceled) → red text on soft red background, `−` at the right end, no state badges.
  - Other changes → `from → to` as today.
  - A coding or grilling task shows a still `◐` in the history, not the animated spinner. Board and other views keep the spinner.
- Entry title words stay as today (command, request in grey for requests, feedback, close).

## Acceptance criteria

- A `/wa-code` session that finished → its entry starts with `✓`.
- A session waiting on a question → `?` blinking purple; blocked → `✗` red; running → spinner.
- A session that ran `/wa-feedback` twice and now runs a third → the first two entries `✓`, the last one the spinner.
- A merged PR entry → `✓ PR #61`; a held PR → `✗` red.
- No entry shows a time.
- A `/wa-task` that created #174 → `#174 <title>` in green on a soft green background, `+` at the right end.
- A cleanup that canceled #163 → red on soft red, `−` at the right end.
- A task moved to coding → `○ → ◐`, no animation in the history.
- Task numbers line up in one column whatever the line kind.
- `cargo test` green in `tui/`, render snapshots updated for each case.

## Implementation

## Review

## Verification

## Feedback
