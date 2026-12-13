---
issue: 220
status: todo
wiki: [[tui]]
note: "Split from #211. Proto: exp/workspaces-proto tui/examples/proto.rs"
created: 2026-12-13
---

## Context / Decisions

- Once inbox and workspace view read the journal, delete the thread model: `domain/thread_*`, `screens/thread_*`, `sources/links.rs`, `scripts/session_links.py`, hidden sessions, thread events, `links.json` writes in board scripts and `board-hook`.
- No migration: old threads are not converted. Old conversations stay reachable with `claude --resume`.
- Update `.whackagent/wiki/tui.md` (Inbox, Thread view, Thread history → workspaces).
- Sprint Workspaces, parent #211. Decisions grilled 2026-12-13.
- Look reference: Rust proto `tui/examples/proto.rs` on branch `exp/workspaces-proto` (run: `cargo run --example proto`), HTML proto `.whackagent/wiki/protos/tui-workspaces.html`. Copy its layout, glyphs, spacing; never the fake data or its shortcuts in code structure.
- Keep `components/`, `theme/`, `terminal/` (PTY) as they are. Reuse validated looks (badges, plan tree, question style); change nothing the task doesn't name.

## Acceptance criteria

- `rg -i "thread|session_links|links.json" tui/src scripts` → no hit outside tests of removed behavior.
- Board scripts no longer write `links.json`.
- `cargo test` green, `scripts/test-board-hook` and `scripts/test-github-board` green.

## Implementation

## Review

## Verification

## Feedback
