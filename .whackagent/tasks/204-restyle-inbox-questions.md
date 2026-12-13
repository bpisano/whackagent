---
issue: 204
status: to-test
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

- Files: `tui/examples/demo.rs`, `tui/src/components.rs`, `tui/src/components/wrap.rs`, `tui/src/domain/session.rs`, `tui/src/screens/inbox.rs`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__a_blank_line_parts_the_questions_from_the_tasks.snap`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__a_long_question_wraps_on_three_lines_cut_with_an_ellipsis.snap`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__a_question_comes_first_then_the_autopilot_with_its_tasks.snap`, `tui/src/sources/sessions.rs`, `tui/src/sources/transcript.rs`, `tui/src/sync/worker.rs`, `tui/src/theme/glyphs.rs`, `tui/tests/common/mod.rs`, `tui/tests/render.rs`
- Build: build ✅ · tests ✅
- `cargo test` is not fully green, so that acceptance criterion is not met: `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task` fails. The sync code is untouched.
- Likely cause, not checked on the base branch: the test hard-codes `mergedAt` 2026-12-01, now older than 7 days, so the done task #6 is missing from the result. It needs its own fix.
- `sync::worker::tests::a_pushed_delivery_shows_at_once_and_survives_a_restart` timed out once in the full run, then passed: flaky.
- Three test/example fixtures outside the brief also needed the `question` → `questions` rename.
- The wiki `tui.md` still says the question shows in the question color: update it.
- Fixed a test outside the task: `sibling_branch_copies_and_a_merged_task_file_change_no_task` hard-coded a merge date of 2026-12-01. Done tasks are kept 7 days, so it started failing with time. It now uses a fresh date; app code unchanged.
- `sync::worker::tests::a_pushed_delivery_shows_at_once_and_survives_a_restart` timed out once earlier, then passed: flaky.

## Review

## Verification

- Build and tests are the proof, no runtime check.

## Feedback
