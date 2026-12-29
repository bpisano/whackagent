---
issue: 238
status: to-close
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

- Files: `README.md`, `tui/src/actions.rs`, `tui/src/actions/background.rs`, `tui/src/actions/open_session.rs`, `tui/src/actions/workspace_launcher.rs`, `tui/src/app.rs`, `tui/src/domain.rs`, `tui/src/domain/workspaces.rs`, `tui/src/domain/workspaces/journal_event.rs`, `tui/src/domain/workspaces/launch.rs`, `tui/src/domain/workspaces/view.rs`, `tui/src/main.rs`, `tui/src/sources/sessions.rs`
- Build: ✅ wa check green
- Tried by hand with Claude Code 2.1.358: `claude --bg --resume` on a live idle session starts a copy. `claude stop`, then resume without flags, keeps the same session id and WA_WORKSPACE. Passing --settings starts a copy, so flags go only to a conversation Claude kept no job folder for (after /clear).
- The TUI itself was not run (verify.mode off): build, clippy and tests are the proof.
- New journal event `launch-failed`: takes back the timeline entry of a command that never started.
- A conversation just sent a command counts as busy until its transcript moves, so two quick launches never stop each other.
- Conversation on screen when its command starts: it shows as starting, then attaches again.
- Beyond the criteria: a conversation open in a terminal tab can't be sent a command, one ended over 7 days ago isn't listed: both get a new workspace. An archived holder comes back to the inbox. /wa-task on a draft follows the same rule.
- Known limit: a /wa-close sent after a merge conflict closes the view of its conversation when that one is on screen.

## Review

validation · 2026-12-29

✅ fixed · tui/src/app.rs:2708 — [correctness] ctrl+z swallowed while a command is sent to the conversation on screen
🟡 tui/src/actions/workspace_launcher.rs:549 — [correctness] failed-resume test fails at `claude stop`, never at the resume → fail only the `--resume` call

diff: 7a8bece0e01f

## Verification

- Idle W5, /wa-autopilot -> runs in W5, no new workspace, no move/absorb: test a_command_runs_in_the_idle_conversation_holding_its_task
- /wa-close in W5 again, timeline keeps every command: same test (timeline lists both commands)
- Holder working or waiting -> new workspace: test a_busy_conversation_or_one_in_a_tab_gets_no_command
- Task held by no workspace -> new workspace: test tasks_of_no_workspace_or_of_several_get_a_new_one
- Two tasks of two workspaces -> one new workspace: test tasks_of_two_workspaces_start_one_new_workspace
- Resume fails -> error in the notice, workspace unchanged: test a_failed_resume_leaves_the_workspace_as_it_was

## Feedback
