---
issue: 155
status: to-close
wiki: [[tui]]
note: Asked in /wa-feedback on #149 (test branch round, 2026-12-09).
created: 2026-12-09
---

## Context / Decisions

- Need: act on a thread's tasks from its side panel, as on the board, without typing a command.
- The panel's task rows take the cursor, like the history entries under them.
  - `shift+tab` into the panel puts the cursor on the first task. `↑↓` walks the tasks, then goes on into the history.
  - The row under the cursor shows the board's selection highlight.
- Keys on a task row reuse the board's: `espace` picks it (multi-select), `⇥` runs the next step of the picked tasks or of the task under the cursor, `↵` opens its conversation, `esc` clears the picks first, then goes back to the inbox.
- Picked rows show as on the board (marked, the others muted).
- Footer shortcuts follow the row under the cursor: task keys on a task, history keys on an entry.
- Reuse the board's selection and next-step code. No new action.
- Out of scope: other board keys (`s`, `x`, `R`, `o`).

## Acceptance criteria

- `shift+tab` from the conversation puts the cursor on the thread's first task, highlighted.
- `↓` from the last task moves the cursor to the first history entry; `↑` from the first entry goes back to the last task.
- `espace` on two to-test tasks marks both; `⇥` then starts the same next step the board starts for those two tasks.
- `⇥` with no pick runs the next step of the task under the cursor.
- `↵` on a task opens its conversation, as on the board.
- `esc` with tasks picked clears them; `esc` again goes back to the inbox.
- The footer shows `espace`, `⇥` and `↵` on a task row, the history keys on a history entry.

## Implementation
stacked on: wa/150-add-task-history-to-threads @ f91420b

- One cursor for the panel: `ThreadRow` (task or history entry) replaces `history_cursor`; `SelectThreadRow` replaces `SelectHistory`.
- `shift+tab` into the panel opens the thread's project, so the board's selection, `Open` and `Act` act on its tasks.
- Board ⇥ code shared: `board::next_step`, `board::run_next`; picked look shared: `picked_emphasis`. `espace` shortcut is `PICK`, also used by the help.
- ⇥ in a thread skips a step that merges PRs: its confirm only shows on the board.

## Review

### Round validation · 2026-12-10

Scope: `ab0a704..HEAD` (stacked on wa/150-add-task-history-to-threads). LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓

- 🟠 [correctness] `app.rs` `shift+tab` kept old board picks outside the thread → autofix: `toggle_thread_focus` trims picks to the thread's tasks, test added. Fixed.
- 🟡 [correctness] `conversation.rs` picks mixing a merge dropped the whole ⇥ step → autofix: `NextStep::without_merges` drops only merges. Fixed.
- 🟡 [elegance] `espace` handler copied from the board → autofix: shared `board::pick`. Fixed.
- 🟡 [elegance] cursor rows rebuilt 3 times a render → autofix: one `cursor()` / `cursor_row()` per render. Fixed.
- 🟡 [structure] `app::ThreadRow` clashed with the inbox widget name → autofix: `ThreadCursor`, `Msg::SelectThreadCursor`. Fixed.
- Delta: rebased onto #150's close (its rows take `ThreadLevel`), `TaskLine::render` takes level + marks. Re-verified clean.

Verdict: clean.


## Verification

## Feedback
