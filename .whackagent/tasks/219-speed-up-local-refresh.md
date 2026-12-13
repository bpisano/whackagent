---
issue: 219
status: todo
wiki: [[tui]]
note: "Split from #211. Proto: exp/workspaces-proto tui/examples/proto.rs"
created: 2026-12-13
---

## Context / Decisions

- Local files refresh through file watching (`notify`, already a dependency): workspace journal, task files, plan files, transcripts.
- Polling stays only for what lives outside: `gh` (board, PRs). Today's intervals (`tui/src/sync/config.rs`: sessions 2 s, git 10 s, PRs 20 s, board 30 s) → keep the remote ones, drop the local ones.
- A journal line written by a session → on screen in under 200 ms.
- CPU at rest must not rise (see #199).
- Sprint Workspaces, parent #211. Decisions grilled 2026-12-13.
- Look reference: Rust proto `tui/examples/proto.rs` on branch `exp/workspaces-proto` (run: `cargo run --example proto`), HTML proto `.whackagent/wiki/protos/tui-workspaces.html`. Copy its layout, glyphs, spacing; never the fake data or its shortcuts in code structure.
- Keep `components/`, `theme/`, `terminal/` (PTY) as they are. Reuse validated looks (badges, plan tree, question style); change nothing the task doesn't name.

## Acceptance criteria

- Append a journal event by hand → TUI shows it in under 200 ms, no key pressed.
- Edit a task file's `status:` → card moves in under 200 ms.
- `sessions` and `git` timers gone from `sync/config.rs`; board and PR polls stay.
- `cargo test` green.

## Implementation

## Review

## Verification

## Feedback
