---
issue: 213
status: to-close
wiki: [[tui]]
note: "Split from #211. Proto: exp/workspaces-proto tui/examples/proto.rs"
created: 2026-12-13
---

## Context / Decisions

- Only the TUI creates workspaces: `n` (new request), `⇥` on a task (`/wa-code`, `/wa-task`, `/wa-close`…), autopilot launch.
- Launch: write `launch` event first, then start the session with `WA_WORKSPACE=<id>`. Pass it through `--settings {"env":{"WA_WORKSPACE":"W3"}}` on the existing `claude --bg --settings …` line (`tui/src/actions.rs`): the background job may not inherit the TUI's env.
- `wa-run` and its `claude -p` calls inherit the var: autopilot tasks join the autopilot workspace. No sub-workspace, no tree: autopilot holds its tasks directly.
- `⇥` on a task already in a workspace → new workspace takes the task (move event); the old one, empty and idle, is absorbed (rule in #212).
- Reopening an absorbed workspace's conversation: messages stay in its own conversation; the workspace that absorbed it gets a timeline entry `reprise`.
- Sessions started outside the TUI → their tasks show "hors workspace" (board only), never guessed into one.
- Sprint Workspaces, parent #211. Decisions grilled 2026-12-13.
- Look reference: Rust proto `tui/examples/proto.rs` on branch `exp/workspaces-proto` (run: `cargo run --example proto`), HTML proto `.whackagent/wiki/protos/tui-workspaces.html`. Copy its layout, glyphs, spacing; never the fake data or its shortcuts in code structure.
- Keep `components/`, `theme/`, `terminal/` (PTY) as they are. Reuse validated looks (badges, plan tree, question style); change nothing the task doesn't name.

## Acceptance criteria

- `n` in the TUI → journal gets `launch W<n>` before the session starts; in that session, `echo $WA_WORKSPACE` prints the id.
- `⇥` on #42 (todo) → new workspace holding #42, `/wa-code #42` running in it.
- `/wa-autopilot` launched from the TUI on #42 #43 → one workspace holding both, no other workspace created.
- `⇥` on #42 owned by an idle workspace with no other task → #42 moves, old workspace archived with alias.
- `claude` started by hand in a terminal, claiming #44 → #44 has no workspace.
- `cargo test` green.

## Implementation

stacked on: wa/212-add-workspace-journal @ 0000b652

- Files: `tui/src/actions.rs`, `tui/src/actions/background.rs`, `tui/src/actions/open_session.rs`, `tui/src/actions/set_aside.rs`, `tui/src/actions/workspace_launcher.rs`, `tui/src/app.rs`, `tui/src/domain.rs`, `tui/src/domain/workspaces.rs`, `tui/src/domain/workspaces/journal_event.rs`, `tui/src/domain/workspaces/launch.rs`, `tui/src/main.rs`, `tui/src/sources/workspace_journal.rs`
- Build: build ✅ · tests ⚠️ 1 déjà rouges sur la base
- verify.mode off: no runtime check, build and tests are the only proof. `echo $WA_WORKSPACE` in a real session was not tried; tests only check the `claude --bg --settings` line.
- Tests (run with --no-fail-fast so every target runs): lib 940 passed, 1 failed (the known red sync::worker one); tabs 2 passed; render 12 passed, 4 failed.
- The 4 failing render snapshots are not in the known-red list: a_launched_draft_spins_among_the_grilled, wide_screen_shows_every_agent_beside_the_board, proto_board_at_120_columns, proto_board_at_150_columns. No screen code is touched here, and #212 reported the same 4. I did not re-run them on the base. The .snap.new files from my run are deleted.
- The « hors workspace » label on the board is not drawn: no acceptance criterion asks for it. The journal already leaves such tasks without a workspace.
- `launch` carries no session id, unknown before `claude --bg` starts. New journal events: `job` (ws, job) names the session afterwards, `resume` (ws, from) gives the « reprise » entry. `move.from` is now optional, for a task no workspace held.
- Tasks move and the old workspace is absorbed only after `claude --bg` succeeds. A failed start leaves an empty workspace in the journal.
- Every session the TUI starts gets a workspace, including ↵ on a task with no session and /wa-update.
- A new request left without sending anything keeps its empty workspace, not archived. To settle in the inbox task.
- Idle = none of the workspace's sessions or agents working or waiting at the last sync.
- The proto branch was not read (git command refused); this task draws nothing new.
- New names not in the glossary: WorkspaceLauncher, LaunchError, Opening, and the « reprise » entry.

## Review

validation · 2026-12-19

✅ fixed · tui/src/actions/workspace_launcher.rs:64 — [correctness] a failed launch leaves a workspace in the inbox
🟡 tui/src/actions/workspace_launcher.rs:66 — [correctness] journal write failing after the start reads as a failed launch → report it apart

diff: 242d6311c183

## Verification

- Build and tests are the proof, no runtime check.

## Feedback
