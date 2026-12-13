---
issue: 218
status: todo
wiki: [[tui]]
note: "Split from #211. Proto: exp/workspaces-proto tui/examples/proto.rs"
created: 2026-12-13
---

## Context / Decisions

- Every local action applies to the screen at once: cancel, archive, move, next step, answer. The task shows a pending mark (spinner) until the real call (board script, `gh`) settles.
- Call fails → change reverted, error in the hint bar status. Only failures and refusals speak; successful actions say nothing.
- `u` undo / `r` redo: global in-memory stack of reversible local actions (cancel, archive, move, state change). Undo = journal inverse event + board call.
- Costly actions with no undo (merge) → toolbar confirm (#217). Nothing else asks.
- `m` moves picked tasks (or the cursor task) to another workspace or "hors workspace": dialog listing workspaces.
- Only external events may lag: a merge on GitHub shows at the next `gh` poll.
- Sprint Workspaces, parent #211. Decisions grilled 2026-12-13.
- Look reference: Rust proto `tui/examples/proto.rs` on branch `exp/workspaces-proto` (run: `cargo run --example proto`), HTML proto `.whackagent/wiki/protos/tui-workspaces.html`. Copy its layout, glyphs, spacing; never the fake data or its shortcuts in code structure.
- Keep `components/`, `theme/`, `terminal/` (PTY) as they are. Reuse validated looks (badges, plan tree, question style); change nothing the task doesn't name.

## Acceptance criteria

- `x` on #42 → canceled on screen with spinner before the board call returns.
- Fake failing board call → #42 back to its state, error shown.
- `x` then `u` → #42 back; `r` → canceled again.
- `m` on #42 → W17 → #42 under W17 at once; `u` → back under W16.
- Canceling a task shows no success message.
- `cargo test` green.

## Implementation

## Review

## Verification

## Feedback
