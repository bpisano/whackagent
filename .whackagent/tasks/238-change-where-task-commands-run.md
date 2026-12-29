---
issue: 238
status: todo
wiki: [[tui]], [[scripts-and-hooks]]
note: "#236 grilled in W5, then /wa-autopilot made W6 and /wa-close made W8: the user lost the conversation they started."
created: 2026-12-29
---

## Context / Decisions

> Relancer une commande dans la conversation qui tient la tâche. #236 grillée dans W5, autopilot a créé W6, close a créé W8.

- Today every command the TUI launches on a task (`/wa-autopilot`, `/wa-feedback`, `/wa-close`) opens a new workspace, moves the task there and absorbs the old one. The user loses the conversation they were in.
- Changes the rule settled at the 2026-12-13 grill ("new workspace taking a task moves it"). Approved by the user 2026-12-29.
- New rule: the task is held by a workspace whose conversation is idle → the TUI sends the command into that conversation. Same workspace: no new one, no `move`, no `absorb`. The run is a new timeline entry of that workspace.
- Idle = neither working nor waiting on the user (the launcher's `busy` jobs). A conversation waiting on a question is busy: its question is not hijacked.
- New workspace, as today, only when:
  - the holding workspace is busy;
  - the task is held by no workspace;
  - the command takes several tasks not all held by the same idle workspace.
- Ended conversation → resumed with the command (`claude --bg --resume <session> <command>`). Live idle job → the command reaches it without a new session id if Claude allows it, else stop it and resume it with the command.
- Cost: autopilot and close already run in a background `wa-captain`, so the conversation only gets its report.
- Code: `tui/src/actions/workspace_launcher.rs` (`start`, `resume`), `tui/src/actions/background.rs`, `tui/src/domain/workspaces/launch.rs` (`opening`, `started`).

## Acceptance criteria

- Task grilled in conversation W5, W5 idle, `/wa-autopilot` launched on it from the TUI → the command runs in W5. No W6 in the inbox, the journal has no `move` or `absorb` for it.
- Same task to-test, W5 idle, `/wa-close` launched → runs in W5 again. The W5 timeline shows grill, autopilot, close.
- Holding workspace working or waiting on a question → a new workspace takes the task, as today.
- Task held by no workspace → a new workspace, as today.
- `/wa-autopilot` on two tasks held by two different workspaces → one new workspace, as today.
- The resume fails → the error shows in the notice, the task stays in its workspace, nothing new in the inbox.

## Implementation

## Review

## Verification

## Feedback
