---
issue: 213
status: todo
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

## Review

## Verification

## Feedback
