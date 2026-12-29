# TUI

Rust terminal app (`tui/`): board of tasks left, inbox right third. Backends `files`, `github`; `tasks.backend: plane` → one line "backend non supporté". Sync, caches, CPU → [[tui-sync]].

## Workspace

One TUI-launched session + its tasks, id `W15` (never shown). Truth = workspace journal, folded by `domain/workspaces.rs`; nothing inferred from sessions. Writers → [[scripts-and-hooks]].

- Only TUI creates one: `n`, `⇥` on task, `↵` on task with no session, autopilot launch, `/wa-update`. `launch` event written first, then `claude --bg --settings` with `WA_WORKSPACE` in env, so `wa` and board scripts journal under it.
- One task = one workspace. `⇥` on task held elsewhere → new workspace takes it; old one, if empty and idle, absorbed (alias kept, archived). Reopening absorbed one adds `reprise` entry.
- Task claimed outside TUI → no workspace, never guessed.
- Lone todo task launches `/wa-autopilot <task>`. `/wa-code` gone, kept only to read old sessions as history.
- Idle = none of its sessions or agents working or waiting at last sync.
- Session of task = session of its workspace. Ended session older than 7 days → `↵` starts new one.
- New request left empty (nothing sent) → workspace archived.
- Code: `domain/workspaces.rs`, `actions/workspace_launcher.rs`.

## Inbox

Root workspaces of all projects. No section labels, 2 blank lines between groups, order:

1. **Action needed**: question, blocked, held PR, to-test, to-close.
2. **Running**.
3. **Waiting**.

- Row: kind icon (autopilot, code, request, grill, close), title, project right in its hue. Session working → growing dots `.` `‥` `…` (all on baseline) replace icon; title never pulses.
- Under it, tasks tight (`○ #201 title`); task coded alone shows its plan tree `▸`. Question → under its task, `▎` faint.
- Every task done or canceled + idle → workspace goes to **Archive** at once. `x` archives by hand (picked workspaces, else cursor). No `Récents`, no day grouping.
- Archive = archived workspaces: out of inbox, found by search (last group). Undo brings one back.
- Refused PR merge → notice with reason.
- Stack merge: next PR retargeted first. GitHub already moved it (`gh pr edit` refused, base right) → merge goes on (`PullRequests::retarget`).
- Empty → `Inbox vide.`
- Code: `screens/inbox.rs`, `domain/workspaces/inbox.rs`, plan tree `domain_components/plan_step.rs`.

## Workspace view

`↵` on workspace or task in it: conversation left (PTY), panel right: tasks with plan, then timeline. Breadcrumb `Inbox › <title>`.

- Tasks: state badge, `#n` title, plan steps `▸`, upcoming dim, done hidden.
- **Timeline** = one entry per command run, newest first: kind icon + command, tree `├─` `└─` of tasks with state path right (`○ → ◐ → ●`). States of one run stay on one line. Hand-typed `/wa-*` extends latest entry. PR merged outside Claude → own entry. No time, label, summary.
- Under entry: question `▎` faint, answer `› ` bold, 3 lines max each. Question = `AskUserQuestion`, else last line ending `?` outside code; answer = picked option or next user message (`sources/transcript/asked.rs`).
- One cursor walks tasks then entries; `↵` on entry opens its conversation.
- `shift+tab` toggles conversation ↔ panel (TUI takes it). `ctrl+z` closes.
- Panel acts on tasks like board: `espace` picks, `⇥` next step; merges stay on board.
- Code: `screens/conversation.rs`, `screens/workspace_timeline.rs`.

## Navigation

One back stack of views. `esc` pops it, clearing selection first. Cursor kept per list by item id (task, workspace, entry), never index: back lands on same item.

- Same keys per object: `↵` open, `⇥` next step, `espace` pick, `x` cancel/archive, `m` move, `u` / `r` undo / redo, `?` help.
- Typed multi-select: first pick sets type; other type → status `sélection : tâches seulement`. `espace` never moves cursor.
- `←` `→` board ↔ inbox. `↑` on first board row → project tabs; `←` `→` / `[` `]` switch.
- `ctrl+c` quits from anywhere.
- Lists (board, inbox, panel) share `components/list.rs`: `↑↓` `jk` row by row, `{` `}` section to section, cursor on rows only, 2 lines off edge.

## Hint bar, prompt, search

- **Hint bar** (`components::Toolbar`): bottom line, keys of what has cursor, status after. Failures and refusals speak there; successes silent.
- **Prompt** (`screens/prompt.rs`): line above it, only while something waits on user. Everything dim except tasks concerned.
  - Merge confirm, the only one (costly, no undo): `? Merger PR #210 branch → main`; several → `Merger 3 PR #210 #211 #212 → main`. `↵` merges, `esc` cancels.
  - Search `/`: `Search : <query>█` + `N résultats` (none while empty). Matches yellow underlined, rest secondary.
- Search scope: board then inbox, top left first; in workspace view its panel. Archive included. `↵` focuses first match, `n` next, `b` previous. `esc` while browsing → typing; `esc` again closes. `↑` `↓` while typing → earlier searches (session only). Changing screen closes it. Code: `app/search.rs`, `screens/search.rs`.

## Undo and optimistic actions

Local actions (cancel, archive, move, next step, answer) show at once, spinner on task until real call (board script, `gh`) settles. Call fails → reverted, error in hint bar.

- `u` undo, `r` redo: one in-memory stack for TUI (`domain/undo.rs`): cancel, archive, move, state change. Undo = inverse journal event + board call.
- Undoing a cancel also unarchives the workspace; sync leaves it there while restore is pending.
- Board changes of one project run one after the other; each task settles alone.
- Picks of several projects: `m`, `⇥`, `s` refuse, `sélection : un seul projet à la fois`.
- `m` → move dialog (`screens/move_tasks.rs`): picked tasks, else cursor task, to a workspace or out of any.
- Only external events lag: GitHub merge shows at next `gh` poll.