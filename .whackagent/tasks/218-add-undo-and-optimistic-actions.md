---
issue: 218
status: to-close
wiki: [[tui]]
note: "Split from #211. Proto: exp/workspaces-proto tui/examples/proto.rs"
created: 2026-12-13
---

## Context / Decisions

- Every local action applies to the screen at once: cancel, archive, move, next step, answer. The task shows a pending mark (spinner) until the real call (board script, `gh`) settles.
- Call fails → change reverted, error in the hint bar status. Only failures and refusals speak; successful actions say nothing.
- `u` undo / `r` redo: global in-memory stack of reversible local actions (cancel, archive, move, state change). Undo = journal inverse event + board call.
- Costly actions with no undo (merge) → toolbar confirm (#217). Nothing else asks.
- `m` moves picked tasks (or the cursor task) to another workspace or "hors workspace": dialog listing workspaces.
- Only external events may lag: a merge on GitHub shows at the next `gh` poll.
- Sprint Workspaces, parent #211. Decisions grilled 2026-12-13.
- Look reference: Rust proto `tui/examples/proto.rs` on branch `exp/workspaces-proto` (run: `cargo run --example proto`), HTML proto `.whackagent/wiki/protos/tui-workspaces.html`. Copy its layout, glyphs, spacing; never the fake data or its shortcuts in code structure.
- Keep `components/`, `theme/`, `terminal/` (PTY) as they are. Reuse validated looks (badges, plan tree, question style); change nothing the task doesn't name.

## Acceptance criteria

- `x` on #42 → canceled on screen with spinner before the board call returns.
- Fake failing board call → #42 back to its state, error shown.
- `x` then `u` → #42 back; `r` → canceled again.
- `m` on #42 → W17 → #42 under W17 at once; `u` → back under W16.
- Canceling a task shows no success message.
- `cargo test` green.

## Implementation

stacked on: wa/216-add-navigation-history @ 277e53d2

- Files: `scripts/board-hook`, `scripts/github-board`, `scripts/test-board-hook`, `scripts/test-github-board`, `scripts/test-wa-clean`, `scripts/test-wa-flow`, `scripts/test-workspaces`, `scripts/wa-flow`, `scripts/workspaces.py`, `tui/examples/demo.rs`, `tui/src/actions.rs`, `tui/src/actions/action.rs`, `tui/src/actions/background.rs`, `tui/src/actions/open_session.rs`, `tui/src/actions/set_aside.rs`, `tui/src/actions/task_files.rs`, `tui/src/actions/task_files/backlog.rs`, `tui/src/actions/workspace_launcher.rs`, `tui/src/app.rs`, `tui/src/app/field.rs`, `tui/src/components.rs`, `tui/src/components/nav_bar.rs`, `tui/src/components/row.rs`, `tui/src/components/wrap.rs`, `tui/src/domain.rs`, `tui/src/domain/pending_task.rs`, `tui/src/domain/session.rs`, `tui/src/domain/task.rs`, `tui/src/domain/undo.rs`, `tui/src/domain/workspaces.rs`, `tui/src/domain/workspaces/inbox.rs`, `tui/src/domain/workspaces/journal_event.rs`, `tui/src/domain/workspaces/launch.rs`, `tui/src/domain/workspaces/view.rs`, `tui/src/domain_components/state_badge.rs`, `tui/src/main.rs`, `tui/src/screens.rs`, `tui/src/screens/board.rs`, `tui/src/screens/board/footer.rs`, `tui/src/screens/conversation.rs`, `tui/src/screens/conversation/below.rs`, `tui/src/screens/help.rs`, `tui/src/screens/inbox.rs`, `tui/src/screens/inbox/thread_row.rs`, `tui/src/screens/inbox/workspace_row.rs`, `tui/src/screens/move_tasks.rs`, `tui/src/screens/snapshots/whackagent__screens__board__tests__a_newer_release_shows_its_offer_and_shift_u_installs_it.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__no_newer_release_shows_no_offer_and_shift_u_does_nothing.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__the_install_shows_its_step_in_place_of_the_sync.snap`, `tui/src/screens/snapshots/whackagent__screens__conversation__tests__a_workspace_shows_its_breadcrumb_tasks_and_timeline.snap`, `tui/src/screens/snapshots/whackagent__screens__help__tests__closes_up_its_sections_when_the_screen_is_short.snap`, `tui/src/screens/snapshots/whackagent__screens__help__tests__moves_the_fewest_sections_under_the_states_when_shorter.snap`, `tui/src/screens/snapshots/whackagent__screens__help__tests__shows_the_states_left_and_every_key_right.snap`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__groups_go_two_blank_lines_apart_without_a_label.snap.new`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__the_newest_action_comes_first_with_the_question_under_its_task.snap.new`, `tui/src/screens/snapshots/whackagent__screens__move_tasks__tests__lists_the_workspaces_of_the_project_then_none.snap`, `tui/src/screens/thread_tasks.rs`, `tui/src/screens/workspace_timeline.rs`, `tui/src/sources.rs`, `tui/src/sources/board_script.rs`, `tui/src/sources/sessions.rs`, `tui/src/sources/transcript.rs`, `tui/src/sources/transcript/asked.rs`, `tui/src/sources/workspace_journal.rs`, `tui/src/sync/collector.rs`, `tui/src/sync/config.rs`, `tui/src/sync/worker.rs`, `tui/src/theme/colors.rs`, `tui/src/theme/glyphs.rs`, `tui/tests/common/mod.rs`, `tui/tests/render.rs`, `tui/tests/snapshots/render__help_shows_the_legend_over_the_board.snap`, `tui/tests/snapshots/render__unreachable_project_offers_a_retry.snap`
- Build: ✅ wa check green
- Keys moved: refresh r → ctrl+r, install u → U (u/r taken by undo/redo).
- x cancels at once, no reason asked (fixed reason "canceled from the TUI").
- Undo of a cancel: issue reopened via github-board set-state --reopen; claim refs not restored; files: dated Canceled line stays.
- x on a workspace archives through the undo stack (journal unarchive).
- Notices in hint bar status; conversation: nav bar.
- Hint bar doesn't list m / u r (legend does); m does nothing in the workspace panel.
- Journal move event: `to` optional (out of any workspace); old lines still parse.
- Two render snapshots edited by hand, not run (help legend, unreachable project retry).
- Misplaced fixup 22512f1c targets the 214→215 merge commit; belongs with step 6.

## Review

validation · 2026-12-19

✅ fixed in #219 · tui/src/main.rs:476 — [correctness] x then u raced on the board
✅ fixed in #219 · tui/src/app.rs:1325 — [correctness] m on tasks of two projects mixed their numbers
✅ fixed in #219 · tui/src/app.rs:1983 — [correctness] several cancels settled as one
✅ fixed in #219 · tui/src/app.rs:1842 — [correctness] canceling a launched task recorded its optimistic state
✅ fixed in #219 · tui/src/app.rs:1868 — [correctness] undo left the workspace archived
✅ fixed in #219 · tui/src/screens/board/sections.rs:86 — [correctness] canceled task's spinner not visible on the board
✅ fixed in #219 · tui/src/screens/conversation.rs:168 — [correctness] x canceled picks of another project

diff: 06ada5c009c1

## Verification

- x on #42 → canceled with spinner before the board answers (Msg::Cancel, pending: true); tests x_shows_the_task_canceled_and_spinning_before_the_board_answers, a_sync_before_the_answer_keeps_the_task_canceled.
- Failing board call → #42 back, error in hint bar status; test a_cancel_the_board_refuses_puts_the_task_back_and_says_why.
- x then u → back (set-state --reopen); r → canceled again; tests u_puts_a_canceled_task_back_and_r_cancels_it_again.
- m on #42 → W17 at once, u → back under W16 (journal move); tests m_moves_a_task_to_another_workspace_at_once_and_u_brings_it_back, screens/move_tasks.rs.
- Cancel shows no success message; test a_cancel_the_board_agrees_to_says_nothing_and_stops_spinning.
- cargo test: red only on pre-existing base failures (sync::worker date test, 2 #214 inbox snapshots).

## Feedback
