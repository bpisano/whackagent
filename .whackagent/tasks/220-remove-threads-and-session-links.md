---
issue: 220
status: to-close
wiki: [[tui]]
note: "Split from #211. Proto: exp/workspaces-proto tui/examples/proto.rs"
created: 2026-12-13
---

## Context / Decisions

- Once inbox and workspace view read the journal, delete the thread model: `domain/thread_*`, `screens/thread_*`, `sources/links.rs`, `scripts/session_links.py`, hidden sessions, thread events, `links.json` writes in board scripts and `board-hook`.
- No migration: old threads are not converted. Old conversations stay reachable with `claude --resume`.
- Update `.whackagent/wiki/tui.md` (Inbox, Thread view, Thread history → workspaces).
- Sprint Workspaces, parent #211. Decisions grilled 2026-12-13.
- Look reference: Rust proto `tui/examples/proto.rs` on branch `exp/workspaces-proto` (run: `cargo run --example proto`), HTML proto `.whackagent/wiki/protos/tui-workspaces.html`. Copy its layout, glyphs, spacing; never the fake data or its shortcuts in code structure.
- Keep `components/`, `theme/`, `terminal/` (PTY) as they are. Reuse validated looks (badges, plan tree, question style); change nothing the task doesn't name.

## Acceptance criteria

- `rg -i "thread|session_links|links.json" tui/src scripts` → no hit outside tests of removed behavior.
- Board scripts no longer write `links.json`.
- `cargo test` green, `scripts/test-board-hook` and `scripts/test-github-board` green.

## Implementation


- Files: `hooks/hooks.json`, `scripts/board-hook`, `scripts/files-board`, `scripts/git_tools.py`, `scripts/github-board`, `scripts/session_links.py`, `scripts/test-bench`, `scripts/test-board-hook`, `scripts/test-github-board`, `scripts/test-wa`, `scripts/test-wa-clean`, `scripts/test-wa-flow`, `scripts/test-wa-round`, `scripts/test-workspaces`, `scripts/wa-clean`, `scripts/wa-flow`, `scripts/wa_config.py`, `scripts/workspaces.py`, `tui/examples/demo.rs`, `tui/src/actions.rs`, `tui/src/actions/background.rs`, `tui/src/actions/link_job.rs`, `tui/src/actions/open_session.rs`, `tui/src/actions/set_aside.rs`, `tui/src/actions/workspace_launcher.rs`, `tui/src/app.rs`, `tui/src/components.rs`, `tui/src/components/nav_bar.rs`, `tui/src/components/row.rs`, `tui/src/components/wrap.rs`, `tui/src/domain.rs`, `tui/src/domain/autopilot_batch.rs`, `tui/src/domain/hidden_sessions.rs`, `tui/src/domain/project.rs`, `tui/src/domain/session.rs`, `tui/src/domain/session_link.rs`, `tui/src/domain/session_target.rs`, `tui/src/domain/session_tree.rs`, `tui/src/domain/thread_action.rs`, `tui/src/domain/thread_events.rs`, `tui/src/domain/thread_history.rs`, `tui/src/domain/thread_level.rs`, `tui/src/domain/thread_place.rs`, `tui/src/domain/workspaces.rs`, `tui/src/domain/workspaces/inbox.rs`, `tui/src/domain/workspaces/journal_event.rs`, `tui/src/domain/workspaces/launch.rs`, `tui/src/domain/workspaces/view.rs`, `tui/src/domain_components/plan_step.rs`, `tui/src/domain_components/state_badge.rs`, `tui/src/hidden_sessions.rs`, `tui/src/lib.rs`, `tui/src/main.rs`, `tui/src/screens.rs`, `tui/src/screens/board.rs`, `tui/src/screens/board/footer.rs`, `tui/src/screens/conversation.rs`, `tui/src/screens/conversation/below.rs`, `tui/src/screens/conversation/task_line.rs`, `tui/src/screens/conversation/task_line/task_row.rs`, `tui/src/screens/inbox.rs`, `tui/src/screens/inbox/thread_row.rs`, `tui/src/screens/inbox/workspace_row.rs`, `tui/src/screens/snapshots/whackagent__screens__conversation__tests__a_conversation_of_no_workspace_says_so_in_its_panel.snap`, `tui/src/screens/snapshots/whackagent__screens__conversation__tests__a_thread_shows_what_happened_to_its_tasks_under_them.snap`, `tui/src/screens/snapshots/whackagent__screens__conversation__tests__a_workspace_shows_its_breadcrumb_tasks_and_timeline.snap`, `tui/src/screens/snapshots/whackagent__screens__conversation__tests__an_autopilot_workspace_shows_its_tasks_beside_its_conversation.snap`, `tui/src/screens/snapshots/whackagent__screens__conversation__tests__shift_tab_puts_the_cursor_on_the_first_task.snap`, `tui/src/screens/snapshots/whackagent__screens__conversation__tests__space_picks_tasks_and_tab_runs_the_boards_next_step_on_them.snap`, `tui/src/screens/snapshots/whackagent__screens__conversation__tests__the_nav_bar_offers_the_history_keys_on_an_entry.snap`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__a_question_comes_first_then_the_autopilot_with_its_tasks.snap`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__an_idle_thread_shows_its_last_message_all_faint.snap`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__attention_comes_first_then_running_then_rest_two_lines_apart.snap`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__finished_threads_from_before_today_fold_under_recents.snap`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__unfolded_recents_group_by_day.snap`, `tui/src/screens/thread_history.rs`, `tui/src/screens/thread_tasks/thread_task_row.rs`, `tui/src/screens/workspace_timeline.rs`, `tui/src/sources.rs`, `tui/src/sources/links.rs`, `tui/src/sources/sessions.rs`, `tui/src/sources/transcript.rs`, `tui/src/sources/transcript/asked.rs`, `tui/src/sources/workspace_journal.rs`, `tui/src/sync/collector.rs`, `tui/src/sync/config.rs`, `tui/src/sync/project_sync.rs`, `tui/src/sync/worker.rs`, `tui/src/theme/colors.rs`, `tui/src/theme/glyphs.rs`, `tui/src/thread_events.rs`, `tui/tests/common/mod.rs`, `tui/tests/render.rs`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__groups_go_two_blank_lines_apart_without_a_label.snap.new`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__the_newest_action_comes_first_with_the_question_under_its_task.snap.new`
- Build: ✅ wa check green
- A task's session = the session of the workspace holding it (Workspaces::session_of_task); claim outside any workspace falls back to a session in the claimed worktree. Ended session older than 7 days → Enter starts a new one.
- Dropped new request: its workspace archived in the journal (App::archive_dropped).
- Refused PR → global notice; StepNote/HeldPr plain strings.
- Renames in app.rs/conversation.rs (ThreadFocus→ConversationFocus, ThreadCursor→TasksCursor…): conflict risk with #216.
- Wiki tui.md (Inbox, Thread view, Thread history), scripts-and-hooks.md (Session links), README.md lines 32-34 still describe threads.

## Review

validation · 2026-12-19

✅ fixed · hooks/hooks.json:43 — [correctness] /clear detached the conversation from its workspace
✅ fixed · README.md:32 — [style] still described threads

diff: 6d3a7ffc2339

validation · 2026-12-21

✅ fixed · tui/tests/snapshots:3 files — [correctness] board snapshots still showed the inbox before #214

diff: f101360cd5a9

## Verification

- rg thread|session_links|links.json in tui/src scripts: only OS-thread code/comments and the two tests asserting no links.json write.
- Board scripts no longer write links.json: session_links.py deleted (helpers moved to scripts/git_tools.py), github-board and board-hook link writes removed, clear-start/clear-end hooks removed.
- cargo test: red only on pre-existing base failures (sync::worker date test, 2 #214 inbox snapshots never committed). scripts/test-board-hook and scripts/test-github-board green.

## Feedback
