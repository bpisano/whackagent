---
issue: 205
status: to-test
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

stacked on: wa/201-land-lost-inbox-fixes @ e6ba18c8
- Files: `tui/src/app.rs`, `tui/src/components/row.rs`, `tui/src/domain/thread_history.rs`, `tui/src/domain_components/state_badge.rs`, `tui/src/screens/conversation.rs`, `tui/src/screens/thread_history.rs`, `tui/src/theme/colors.rs`, `tui/src/theme/glyphs.rs`
- Build: build ✅ · tests ✅
- verify.mode off: no runtime check; build and tests are the only proof
- The base commit e6ba18c8 (#201) has code and test changes but no snapshots, so tests could not pass there. I regenerated them all: 4 board snapshots in tui/tests/snapshots and the inbox `a_task_row_shows_the_cursor_and_the_picks` change for #201 reasons, not #205
- In the regenerated thread snapshots at 102 columns, the nav bar title and shortcuts overlap (`wespace sélectionner`). The history code does not draw the nav bar; worth a separate look
- The stale snapshot `space_picks_tasks_and_tab_runs_the_boards_next_step_on_them.snap` matches no test by that name; left in place
- My picks, as I did not open the proto: background from `#n` to the right edge (tree guide bare), dim ✓, blue ◐, bold red for canceled lines (existing danger tone), RGB values for the soft backgrounds
- The unused `FEEDBACK` and `CLOSE` glyphs are removed
- The help legend does not list ◐

## Review

## Verification

- Build and tests are the proof, no runtime check.

## Feedback
