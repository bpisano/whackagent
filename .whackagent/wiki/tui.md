# TUI

Rust terminal app (`tui/`): board of tasks left, inbox right third. Reads tasks per backend, sessions from Claude transcripts.

## Inbox

Replaced agents panel (#148). Where user sends requests, follows what happens.

- **Thread** = one session user launched: request, `/wa-code`, `/wa-autopilot`, `/wa-task`. Task coded twice → two threads.
- Row: kind icon (request bubble, code laptop, grill checklist), session title, project right. Under it:
  - question → question text, question color
  - autopilot → its tasks + state icons; coding task → plan tree `├─ ▸` current step, upcoming steps, no bar
  - else → last message, faint when idle
- Groups, 2 blank lines between, top = your action needed (#161):
  1. **Action needed**, bright: question, blocked, held PR not opened yet (#159), or idle thread whose own session moved a task to `todo` / `to-test` / `to-close`, task still there. Any day, until task moves. Icon = most urgent state badge: `?` (pulses) > `✗` (blocked, held PR) > to-close > `●` > `○` (`ThreadAction`).
  2. **Running**: dim text, state icons + project in color.
  3. **Idle today**: all dim, newest first.
- Thread only showing a task it didn't move stays dim. Merged → done → idle.
- **Inbox zero**: only today's threads. Finished → `Récents` at midnight; action needed or running stays, archived → `Récents`. `x` archives early. `Récents` keeps 7 days, by day, folded.
- `n` → new request in open project (`nouvelle demande`). Empty → `Inbox vide.`
- Empty request left (no message sent) → job stopped, thread dropped: `dropped` flag in hidden sessions file, survives restart. Reopened existing thread left without message stays.
- Request creating a task: `create` writes a session link (`scripts/session_links.py`), task shows under thread.
- Ended sessions read from transcripts (7 days, cached per mtime); unreadable transcript skipped, rest stays. ↵ on ended thread resumes it.
- Code: `screens/inbox.rs`, `domain/thread_place.rs` (today / Récents), shared plan tree `domain_components/plan_step.rs`.

## Thread view

`↵` on a thread (#149) → its Claude conversation embedded left (PTY), `Tâches` panel right: thread's tasks, state icons, plan tree, same look as inbox.

- Thread tasks = `Project::thread_tasks`: autopilot batch, else linked tasks + tasks its `/wa-*` commands name at head of args (`#42`, `12,13`, slug; #187). Rest of args links nothing, unknown ref ignored. Works before any claim, on `files` too. Shared by inbox + thread view.
- Every conversation is a thread (#160): inbox `↵`, `n`, `↵` on a board task → same view. Panel always shown at min width, conversation takes the rest. No task → `Aucune tâche`.
- New session (`n`, task with no session) → panel empty, bound to the session its launch job starts, then fills like any thread.
- `shift+tab` toggles focus conversation ↔ tasks; TUI takes it from Claude, never sent. `esc` closes from tasks only (in conversation it's Claude's). `ctrl+z` closes from both.
- Reopened thread continues same session: live → attach, ended → resume, context kept.
- Code: `screens/conversation.rs`, `screens/thread_tasks.rs`.

## Thread history

Thread view right panel, under the thread's tasks (#150): one entry per session that touched one of its tasks, newest first.

- Entry: kind icon + command (`/wa-task`, `/wa-code`, `/wa-feedback`, `/wa-close`…); request or feedback adds its summary in gray.
- Under it: `├─` / `└─` tree of tasks touched, state icons `from → to` far right. No state change → no icon. `done` → gray `✓`.
- `↑↓` walks the history, `↵` opens the entry's conversation.
- Source: session links (`links.json`, cache, no migration) + `gh` + each session's first message. Merge outside Claude → PR entry, no conversation. → [[scripts-and-hooks]]
- Held PRs at merge pass (#159) go to their thread, not a global notice:
  - conflict (+ PRs stacked on it) → reason rides in `/wa-close` args (`/wa-close #131 PR #140 en conflit`), history line shows it.
  - refused, task known → thread event (`thread-events.json`) on the thread whose last `/wa-close` touched the task: line `PR #140 non mergée : <reason>`, thread in Action needed, icon `✗`, until opened. Events kept as long as `Récents` (7 days).
  - no thread (not tried, no task, `/wa-close` failed to start) → global notice as before.

## Task selection in threads

Thread panel acts on its tasks like the board (#155).

- One cursor walks tasks and history entries (`ThreadCursor`).
- `shift+tab` into the panel opens the thread's project: board selection, `Open`, `Act` work on its tasks. Board picks outside the thread dropped on entry.
- `espace` picks (shared `board::pick`), `⇥` runs the next step (shared `board::run_next`). Merges stay on the board: `⇥` on picks with a PR to merge starts the rest only.

## Lists

Board, inbox, thread panel scroll + jump alike (#185): shared `components/list.rs`.

- `List` of lines: blank, text, row. Cursor stands on rows only. Blank line = section edge.
- `↑↓` / `jk` row by row, `{` `}` section to section (`ListMove::from_key`). Board: task blocks. Inbox: thread to thread. Thread panel: tasks ↔ history entries.
- Scroll keeps cursor 2 lines off edges, like board always did.
- Thread panel = one page: tasks, then history. `↓` past tasks scrolls them away.
