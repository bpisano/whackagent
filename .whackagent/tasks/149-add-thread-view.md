---
issue: 149
status: to-close
wiki: [[tui]], [[glossary]]
note: Split from #148 Add TUI inbox.
created: 2026-12-09
---

## Context / Decisions

- Proto: [[protos/148-add-tui-inbox]] · https://claude.ai/artifact/GkTwtLKjbhPvQBYnFNTbaS (v14).
- `↵` on a thread opens its Claude conversation embedded (PTY, as today), left. Right: `Tâches`, the thread's tasks with their state icon and plan tree, same look as the inbox.
- A thread with no task: the conversation takes the full width.
- `shift+tab` switches focus between the conversation and the tasks. The TUI takes it from Claude: the user never changes Claude modes in the TUI.
- `ctrl+z` closes the thread from either side. `esc` closes only from the tasks: in the conversation it stays Claude's.
- `n` in a thread answers in the same session: its context is kept (e.g. "merge #139 on main, not on the sprint" to an autopilot).
- History in the right panel: #150.

## Acceptance criteria

- `↵` on an autopilot thread shows its conversation left and its tasks right.
- `↵` on a request with no task shows the conversation full width.
- `shift+tab` in the conversation moves focus to the tasks; `shift+tab` again gives the keys back to Claude.
- `ctrl+z` from the conversation or the tasks goes back to the board and inbox.
- `esc` in the tasks goes back to the inbox; `esc` in the conversation reaches Claude.
- Typing a message in a reopened autopilot thread continues the same session: Claude answers with the run's context.

## Implementation

stacked on: wa/148-add-tui-inbox @ 4e51926

- Thread tasks: `Project::thread_tasks(session)` (autopilot batch, else linked tasks), shared by inbox and thread view. `screens/thread_tasks.rs` `TaskLine` builds + draws task and step lines; `thread_task_row.rs` moved there.
- Split: `screens/conversation.rs` body = PTY left, `Tâches` panel right (`Panel::width`, moved from board.rs). No task, or window < 102 cols → PTY full width. `main.rs` `fit()` resizes the PTY to the left rect before each redraw.
- Focus: `ThreadFocus { Conversation, Tasks }`, reset to Conversation on open. `shift+tab` toggles, never sent to Claude (swallowed without pane). `esc` closes from Tasks only. `ctrl+z` closes from both. Nav bar shows per-focus shortcuts (`with_shortcuts`).
- Same session: no change. ↵ → `Session::target()`: Attach live, Resume ended.
- README TUI section.
- Notes:
  - No ↑↓ / cursor in Tâches: history walk is #150. Focus shows in nav bar only.
  - Label back to Claude: `claude` (glossary: conversation = Session alias).
  - Task conversations from the board and new requests stay full width; shift+tab swallowed there too.
  - Pane cut at its height, no scroll.

## Review

### Round validation · 2026-12-10

Scope: `981e796..HEAD` (stacked on wa/148-add-tui-inbox). LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓

- 🟡 [style] `thread_tasks.rs:22` `TaskLine` doc said "a step left in the plan of a coded one" → autofix: "a step left in its plan". Fixed.

Verdict: clean.

## Verification

- lint-skills ✅ · clippy `-D warnings` ✅ · build ✅
- `cargo test`: 829 ✅, 1 ❌ known date-bound `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task` (fails on base). `loads_a_large_snapshot_within_its_budget` flaked once on timing, green on rerun.
- Runtime check: off.
