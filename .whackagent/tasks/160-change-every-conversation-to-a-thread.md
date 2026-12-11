---
issue: 160
status: to-close
wiki: [[tui]]
note: Opening a new conversation with n must also show the sidebar with tasks and history. Empty at first, filled as I talk or create tasks. Easy access to references.
created: 2026-12-09
---

## Context / Decisions

> lorsque j'ouvre une nouvelle conversation avec n, ça doit aussi afficher la sidebar avec les tâches et l'historique. Au début c'est vide mais si je commence à parler ou créer des tâches, il faut que ça se mette dedans.

Every conversation is a thread: the conversation plus its history and linked tasks. The TUI never shows a conversation alone.

- Today the thread panel shows only for `Subject::Session` with at least one task, on a wide enough screen (`shows_thread_tasks`, `thread_tasks`, `PANEL_MIN_SCREEN_WIDTH` in `app.rs`). `n` opens `Subject::New`, `↵` on a board task opens `Subject::Task`: no panel.
- All three ways in give the same thread view: inbox, `n`, `↵` on a board task.
- Before its session is known, the panel shows empty. Once it appears, the conversation becomes that thread (same as opening it from the inbox):
  - resumed session → its known id.
  - new session (`n`, or a task with no session) → the newest session started in that folder after the keypress.
- Tasks and history fill on their own: `create` and `claim` already write session links (`github-board link_session`), runs come from the transcript.
- Panel shown with no task too, existing threads included. Empty task list → `Aucune tâche`. Empty history → nothing.
- Width threshold dropped: panel always shown at its minimum width, the conversation takes the rest.
- Out of scope: new panel content, changes to the inbox.

Glossary row, to add once the sprint lands (tree dirty today):
`+ Concept · Thread — a conversation with its history and linked tasks · Session (TUI)`

## Acceptance criteria

- On the board, `n` → conversation opens with the panel beside it, task list reads `Aucune tâche`, history empty.
- In that conversation, run `/wa-draft Add Apple login` → the new task shows in the panel without reopening it; the run shows in its history.
- Back to the inbox → that conversation is a thread there; opening it shows the same view.
- `↵` on a board task with no session → same empty-then-filled panel; with a session → its thread with its tasks and history.
- An inbox thread with no task → panel shown, `Aucune tâche`.
- Terminal narrower than the old threshold → panel still shown, conversation beside it.

## Implementation

- Merged origin/sprint/inbox (33160212) into the task branch first: it was cut from an old sprint/inbox.
- `App.thread: Option<ThreadSession>`: `Known(id)` (inbox, task resuming a session), `Job(job)` (task attached to a running job), `Started{cwd, since, listed}` (`n`, task with no session).
- `bind_thread()` on entry and after `set_projects`. `Started` binds the newest session in that folder, not listed at the keypress, not an agent, active since the keypress. Bound → `Known`, fixed.
- `App::conversation()` returns `Subject::Session` once bound. `App::thread()` is new, public.
- Panel always shown at `Panel::width`. Inbox width gate unchanged. `shows_thread_tasks()` = thread lists tasks: empty panel never takes focus.
- Empty panel: `Aucune tâche`, dim, no history.
- `thread_history`, `HistoryEntry::history`, `TaskLine::of` signatures untouched.
- Glossary row left for the sprint landing, as the task says.

## Review

Round `validation` (base `origin/sprint/inbox` @ 33160212):
- 🟡 app.rs [correctness] `Started` bound by folder + recency, a later session in same folder could win → fixed (bound by the launch job, cwd fallback only)
- 🟡 conversation.rs [elegance] awkward emptiness check → fixed
- 🟡 conversation.rs [elegance] `thread()` wrapper → fixed (removed)
- Round 2: 🟡 [elegance] `Aucune tâche` written twice → fixed (one let-else)
- Round 3: clean. LENSES style ✓ · elegance ✓ · structure ✓ · correctness ✓

## Verification

- Build: lint-skills, clippy -D warnings, release build green.
- Tests: 863 passed. `sibling_branch_copies_and_a_merged_task_file_change_no_task` fails on base too. One other `sync::worker` test fails per full run, a different one each time, passes alone: flaky under load, sync untouched.
- New tests: new conversation binds its new session (not an existing one), task with and without session, narrow terminal keeps the panel, empty thread panel snapshot.
- 3 snapshots updated: each adds the panel with `Aucune tâche`.
- `/wa-draft` live fill covered only through binding tests with a `Create` link.
- No runtime check: verify off.

## Feedback
