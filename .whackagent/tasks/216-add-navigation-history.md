---
issue: 216
status: to-close
wiki: [[tui]]
note: "Split from #211. Proto: exp/workspaces-proto tui/examples/proto.rs"
created: 2026-12-13
---

## Context / Decisions

- One navigation model for every screen: a back stack of views. `esc` pops it (after clearing a selection first).
- Cursor kept per list, by item id (task number, workspace id, entry id), never by index: coming back lands on the same item even if the list moved.
- Keys same everywhere per object type (task, workspace, entry): `↵` open, `⇥` next step, `espace` pick, `x` cancel/archive, `m` move, `o` open PR, `u`/`r` undo/redo (#218), `?` help, `jk` `{}` `gG`.
- Typed multi-select: the first pick sets the type; picking another type → status `sélection : tâches seulement`. `espace` never moves the cursor.
- Main screen: `←` `→` board ↔ inbox. `↑` on the board's first row → project tabs focused; `←` `→` / `[` `]` switch project; `↓` `↵` `esc` back to board.
- `⌃C` quits from anywhere: prompt, dialog, search, conversation. Never swallowed.
- Sprint Workspaces, parent #211. Decisions grilled 2026-12-13.
- Look reference: Rust proto `tui/examples/proto.rs` on branch `exp/workspaces-proto` (run: `cargo run --example proto`), HTML proto `.whackagent/wiki/protos/tui-workspaces.html`. Copy its layout, glyphs, spacing; never the fake data or its shortcuts in code structure.
- Keep `components/`, `theme/`, `terminal/` (PTY) as they are. Reuse validated looks (badges, plan tree, question style); change nothing the task doesn't name.

## Acceptance criteria

- Inbox cursor on #201 → `↵` → `esc` → cursor back on #201.
- In W15, cursor on an entry → open another view → `esc` → same entry.
- `espace` on a task then on a workspace → workspace not picked, status message shown; cursor did not move.
- `↑` on the board's first task → project tabs focused; `→` → next project.
- `⌃C` while the merge confirm is shown → TUI quits.
- `cargo test` green.

## Implementation

stacked on: wa/214-add-workspace-inbox @ f63ef323

- Files: `scripts/board-hook`, `scripts/github-board`, `scripts/test-board-hook`, `scripts/test-github-board`, `scripts/test-wa-clean`, `scripts/test-wa-flow`, `scripts/test-workspaces`, `scripts/wa-flow`, `scripts/workspaces.py`, `tui/examples/demo.rs`, `tui/src/actions.rs`, `tui/src/actions/background.rs`, `tui/src/actions/open_session.rs`, `tui/src/actions/set_aside.rs`, `tui/src/actions/workspace_launcher.rs`, `tui/src/app.rs`, `tui/src/components.rs`, `tui/src/components/nav_bar.rs`, `tui/src/components/row.rs`, `tui/src/components/wrap.rs`, `tui/src/domain.rs`, `tui/src/domain/session.rs`, `tui/src/domain/workspaces.rs`, `tui/src/domain/workspaces/inbox.rs`, `tui/src/domain/workspaces/journal_event.rs`, `tui/src/domain/workspaces/launch.rs`, `tui/src/domain/workspaces/view.rs`, `tui/src/domain_components/state_badge.rs`, `tui/src/main.rs`, `tui/src/screens.rs`, `tui/src/screens/board.rs`, `tui/src/screens/board/footer.rs`, `tui/src/screens/conversation.rs`, `tui/src/screens/conversation/below.rs`, `tui/src/screens/inbox.rs`, `tui/src/screens/inbox/thread_row.rs`, `tui/src/screens/inbox/workspace_row.rs`, `tui/src/screens/snapshots/whackagent__screens__conversation__tests__a_workspace_shows_its_breadcrumb_tasks_and_timeline.snap`, `tui/src/screens/thread_tasks.rs`, `tui/src/screens/workspace_timeline.rs`, `tui/src/sources.rs`, `tui/src/sources/sessions.rs`, `tui/src/sources/transcript.rs`, `tui/src/sources/transcript/asked.rs`, `tui/src/sources/workspace_journal.rs`, `tui/src/sync/collector.rs`, `tui/src/sync/config.rs`, `tui/src/sync/worker.rs`, `tui/src/theme/colors.rs`, `tui/src/theme/glyphs.rs`, `tui/tests/common/mod.rs`, `tui/tests/render.rs`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__groups_go_two_blank_lines_apart_without_a_label.snap.new`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__the_newest_action_comes_first_with_the_question_under_its_task.snap.new`
- Build: ✅ wa check green
- ⌃C in a conversation quits the TUI, no longer sent to Claude (per task decision).
- esc in panel = back one view; ctrl+z still goes home and clears the stack.
- Inbox task rows: only ↵ and espace wired; ⇥ x m o not yet (needs its own task).
- Thread history cursor still by index (#220 area).
- Wiki tui.md Lists/Inbox: ↑↓ walks workspaces and their tasks, {} jumps workspace to workspace.

## Review

validation · 2026-12-19

✅ fixed in #219 · tui/src/screens/inbox.rs:156 — [correctness] inbox keys acted on the board's hidden cursor
✅ fixed in #219 · tui/src/main.rs:368 — [correctness] keys went to the conversation left while another one started
✅ fixed in #219 · tui/src/app.rs:1400 — [correctness] selection notice never cleared
🟡 tui/src/screens/board.rs:105 — [correctness] o = open PR, g/G, m and ? in the workspace panel never built → product choice

diff: 4b3d05553b37

## Verification

- Inbox #201 → ↵ → esc → cursor back on #201: inbox cursor on task rows, back via Msg::Back; test inbox::esc_from_a_task_opened_in_the_inbox_puts_the_cursor_back_on_it.
- W15 entry → other view → esc → same entry: conversation back stack, timeline cursor by EntryId; tests conversation::esc_lands_on_the_same_entry_after_the_timeline_moved, esc_goes_back_to_the_entry_its_conversation_was_opened_from.
- espace task then workspace → not picked, status "sélection : tâches seulement", cursor still; test inbox::a_workspace_is_never_picked_beside_a_task.
- ↑ on board first task → tabs, → next project: already worked, test added.
- ⌃C quits from merge confirm and conversation: ActiveScreen::on_key returns Quit first; tests control_c_quits_from_the_merge_confirm, control_c_quits_from_the_conversation.
- cargo test: red only on pre-existing base failures (sync::worker date test, 2 #214 inbox snapshots never committed).

## Feedback
