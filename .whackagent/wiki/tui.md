# TUI

Rust terminal app (`tui/`): task board left, inbox right third. Backends `files`, `github`; `tasks.backend: plane` → one line "backend non supporté". Sync, caches, CPU → [[tui-sync]].

## Projects

Tab bar = only projects user added. Sessions, transcripts never add tab: was crowded with every project and prototype. List = `tabs.json` (`domain/tabs.rs`).

- Older `tabs.json` (no `chosen` marker): keeps roots with `.whackagent/config.md`, saved at once. Runs once; project added later without config stays.
- `x` on focused tab removes project: files, sessions untouched; workspaces leave inbox, return when re-added. `u` puts tab back same place.
- Dim `+` ends tab bar. No project → empty state offering `+`.

### Import view

`+` on board or tabs → full screen (`Mode::Import`), one scrolling column.

- **Suggestions**: main checkouts with `.whackagent/config.md`, not added. Linked worktrees left out. None → no section.
- **Dossiers**: home tree, all folded. Right side: `ajouté` or `.whackagent`.
- `↵` folds / unfolds folder, adds suggestion. `→` `←` in / out. `+` adds row; on added one, opens its tab. Added → new tab open on its board.
- Search: main screen's keys, on folder name. Suggestions never move or hide, only highlighted. Tree keeps found folders + dim path to them, even never opened. `↵` on found folder → leaves search, unfolds it.
- One background home scan feeds tree, search, suggestions; results show as they come (`sources/folder_scan.rs`). Skipped: hidden, `~/Library`, `node_modules`, build outputs, symlinks, unreadable.
- Out of scope: folders outside home, several adds at once, creating folder, mouse.
- Code: `screens/import_project.rs`, `app/import.rs`, `domain/folders.rs`. Task #235.

### Setup row

Added project without config → gear row `Configurer whackagent` on top of board, where update row (`↻`) goes. Never both.

- `↵` starts `/wa-setup` in project, opens its conversation at once: setup asks from start.
- Left before end → row spins; `?` once turn ends without config (waits on user). `↵` reopens.
- Config written → row goes, board loads.

## Workspace

One TUI-launched session + its tasks, id `W15` (never shown). Truth = workspace journal, folded by `domain/workspaces.rs`; nothing inferred from sessions. Writers → [[scripts-and-hooks]].

- Only TUI creates one: `n`, `⇥` on task, `↵` on task with no session, autopilot launch, `/wa-update`; command on task only when [no session can take it](#where-a-command-runs). `launch` event written first, then `claude --bg --settings` with `WA_WORKSPACE` in env, so `wa` and board scripts journal under it.
- One task = one workspace. New workspace launched on held task takes it; old one, if empty and idle, absorbed (alias kept, archived). Reopening absorbed one adds `reprise` entry.
- Task claimed outside TUI → no workspace, never guessed.
- Lone todo task launches `/wa-autopilot <task>`. `/wa-code` gone, kept only to read old sessions as history.
- Idle = no session or agent of it working or waiting at last sync.
- Task session = its workspace session. Ended session older than 7 days → `↵` starts new one.
- New request left empty (nothing sent) → workspace archived.
- Code: `domain/workspaces.rs`, `actions/workspace_launcher.rs`.

## Where a command runs

Command on task (`⇥`: `/wa-task` on draft, `/wa-autopilot`, `/wa-feedback`, `/wa-close`) goes to session holding it: user keeps one they started. Same workspace, no `move`, no `absorb`, one more timeline entry. Archived holder → back in inbox. `wa-captain` does heavy work in background, session only gets report.

New workspace takes task when:

- no workspace holds it, or command's tasks not all held by same one;
- holder busy: working, or waiting on user (its question never hijacked);
- command sent to holder, its transcript not moved yet: two quick launches never stop each other;
- session in terminal tab (can't be sent one) or no longer listed (ended > 7 days).

Sending (`WorkspaceLauncher::run`, `domain/workspaces/launch.rs`):

1. `launch` written in holder first, so next launch sees it taken.
2. Live session → `claude stop`: resuming running one starts a copy.
3. `claude --bg --resume <session> <command>`, no flags: same session id, same `WA_WORKSPACE`. Any flag → copy. Exception: no job folder in `~/.claude/jobs` (after `/clear`) → `--settings` passed again.
4. Fails → `launch-failed` takes entry back, error shown, task stays.

- `/clear` changes session id, not job id: job read from `jobId` of session file.
- Session on screen when sent: shows as starting, then reattaches. Left meanwhile → stays closed.
- Known limit: `/wa-close` sent after merge conflict closes its view when on screen.
- Why: task #238.

## Inbox

Root workspaces of all added [projects](#projects). No section labels, 2 blank lines between groups, order:

1. **Action needed**: question, blocked, held PR, to-test, to-close.
2. **Running**.
3. **Waiting**.

- Row: kind icon (autopilot, code, request, grill, close), title, project right in its hue. Session working → growing dots `.` `‥` `…` (all on baseline) replace icon; title never pulses.
- Under it, tasks tight (`○ #201 title`); task coded alone shows its plan tree `▸`. Question → under its task, `▎` faint.
- All tasks done or canceled + idle → workspace goes to **Archive** at once. `x` archives by hand (picked workspaces, else cursor). No `Récents`, no day grouping.
- Archive = archived workspaces: out of inbox, found by search (last group). Undo brings one back.
- Refused PR merge → notice with reason.
- Stack merge: next PR retargeted first. GitHub already moved it (`gh pr edit` refused, base right) → merge goes on (`PullRequests::retarget`).
- Empty → `Inbox vide.`
- Code: `screens/inbox.rs`, `domain/workspaces/inbox.rs`, plan tree `domain_components/plan_step.rs`.

## Workspace view

`↵` on workspace or task in it: conversation left (PTY), panel right: tasks with plan, then timeline. Breadcrumb `Inbox › <title>`.

- Tasks: state badge, `#n` title, plan steps `▸`, upcoming dim, done hidden.
- **Timeline** = one entry per command run, newest first: kind icon + command, tree `├─` `└─` of tasks with state path right (`○ → ◐ → ●`). States of one run stay on one line. Hand-typed `/wa-*` extends latest entry. PR merged outside Claude → own entry. No time, label, summary.
- Under entry: question `▎` faint, answer `› ` bold, 3 lines max each. Question = `AskUserQuestion`, else last line ending `?` outside code; answer = picked option or next user message (`sources/transcript/asked.rs`). Several commands in one session → each question under run that asked it.
- One cursor walks tasks then entries; `↵` on entry opens its conversation.
- `shift+tab` toggles conversation ↔ panel (TUI takes it). `ctrl+z` closes.
- Panel acts on tasks like board: `espace` picks, `⇥` next step; merges stay on board.
- Code: `screens/conversation.rs`, `screens/workspace_timeline.rs`.

## Navigation

One back stack of views. `esc` pops it, clearing selection first. Cursor kept per list by item id (task, workspace, entry), never index: back lands on same item.

- Same keys per object: `↵` open, `⇥` next step, `espace` pick, `x` cancel/archive, `m` move, `u` / `r` undo / redo, `?` help.
- Typed multi-select: first pick sets type; other type → status `sélection : tâches seulement`. `espace` never moves cursor.
- `←` `→` board ↔ inbox. `↑` on first board row → project tabs; `←` `→` / `[` `]` switch, `(` `)` move tab, `x` removes, `+` adds.
- `ctrl+c` quits from anywhere.
- Lists (board, inbox, panel) share `components/list.rs`: `↑↓` `jk` row by row, `{` `}` section to section, cursor on rows only, 2 lines off edge.

## Hint bar, prompt, search

- **Hint bar** (`components::Toolbar`): bottom line, keys of what has cursor, status after. Failures, refusals speak there; successes silent.
- **Prompt** (`screens/prompt.rs`): line above it, only while something waits on user. Everything dim except tasks concerned.
  - Merge confirm, the only one (costly, no undo): `? Merger PR #210 branch → main`; several → `Merger 3 PR #210 #211 #212 → main`. `↵` merges, `esc` cancels.
  - Search `/`: `Search : <query>█` + `N résultats` (none while empty). Matches yellow underlined, rest secondary.
- Search scope: board then inbox, top left first; in workspace view its panel. Archive included. `↵` focuses first match, `n` next, `b` previous. `esc` while browsing → typing; `esc` again closes. `↑` `↓` while typing → earlier searches (session only). Changing screen closes it. Code: `app/search.rs`, `screens/search.rs`.

## Undo and optimistic actions

Local actions (cancel, archive, move, next step, answer) show at once, spinner on task until real call (board script, `gh`) settles. Call fails → reverted, error in hint bar.

- `u` undo, `r` redo: one in-memory stack for TUI (`domain/undo.rs`): cancel, archive, move, state change, project removal (not addition: `x` does it). Undo = inverse journal event + board call; removal: tab put back, `tabs.json` saved.
- Undoing cancel also unarchives workspace; sync leaves it there while restore pending.
- Board changes of one project run one after other; each task settles alone.
- Picks of several projects: `m`, `⇥`, `s` refuse, `sélection : un seul projet à la fois`.
- `m` → move dialog (`screens/move_tasks.rs`): picked tasks, else cursor task, to a workspace or out of any.
- Only external events lag: GitHub merge shows at next `gh` poll.