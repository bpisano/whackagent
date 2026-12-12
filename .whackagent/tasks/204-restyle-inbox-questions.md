---
issue: 204
status: todo
wiki:
note: "Split from #203. Proto validated 2026-12-11: https://claude.ai/artifact/XP24BB1bP3VqsLh27EoFrL (Inbox view)."
created: 2026-12-12
---

## Context / Decisions

- Inbox part of the approved "Inbox question" proto (v11). Today the inbox shows the question on one line (`Entry::Question`, `tui/src/screens/inbox.rs`).
- Style:
  - Question in secondary colour, not bold, no extra `?` (the blinking `?` stays on the thread title).
  - Faint `▎ ` before each line.
  - Wrapped to the panel width, 3 lines max; cut → last line ends in `…`.
  - Several questions asked at once → each one, a blank line between.
  - A blank line between the questions and the thread's tasks.
- Same wrap/cut rule as #203's history block: share it if #203 landed first.

## Acceptance criteria

- A thread waiting on a long question → under its title, the question in grey on up to 3 lines, each starting with `▎`, the last ending in `…`.
- A short question → one line, no `…`.
- An `AskUserQuestion` with 2 questions → 2 blocks, a blank line between.
- A blank line separates the questions from the task rows.
- The thread title keeps its blinking `?`.
- `cargo test` green in `tui/`, inbox render snapshots updated.

## Implementation

## Review

## Verification

## Feedback
