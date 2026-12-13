---
issue: 214
status: todo
wiki: [[tui]]
note: "Split from #211. Proto: exp/workspaces-proto tui/examples/proto.rs"
created: 2026-12-13
---

## Context / Decisions

- Inbox (right panel, main screen) lists root workspaces of all projects from the journal fold. Replaces threads.
- Row: kind icon (Nerd: autopilot 󰚩, code , request , grill , close ), title, project right in its hue. Tasks under it at `DETAIL_INDENT`, tight rows `○ #201 title`. No workspace id shown.
- Question of a task → under that task, `▎` faint + secondary text (v11 style).
- Order, no section labels, 2 blank lines between groups: action needed (question, blocked, to-test, to-close) > running > waiting.
- All tasks done or canceled + idle → workspace leaves to archive (undo in #218). `x` archives by hand.
- Empty inbox → `Inbox vide.`
- Margins and indents = today's inbox constants (`SCREEN_MARGIN`, `PANEL_GAP`, `Panel::width`, `ROW_INDENT`, `ICON_GAP`).
- Sprint Workspaces, parent #211. Decisions grilled 2026-12-13.
- Look reference: Rust proto `tui/examples/proto.rs` on branch `exp/workspaces-proto` (run: `cargo run --example proto`), HTML proto `.whackagent/wiki/protos/tui-workspaces.html`. Copy its layout, glyphs, spacing; never the fake data or its shortcuts in code structure.
- Keep `components/`, `theme/`, `terminal/` (PTY) as they are. Reuse validated looks (badges, plan tree, question style); change nothing the task doesn't name.

## Acceptance criteria

- Journal with W15 (autopilot, #199 running, #201 with a question) and W16 (#42 to-test) → W16 first, then W15; #201's question under #201.
- A workspace whose tasks are all done and idle → not in the inbox; found in archive.
- `x` on a workspace → archived at once.
- No section label, 2 blank lines between groups (render snapshot).
- No workspace id on any row (render snapshot).
- `cargo test` green.

## Implementation

## Review

## Verification

## Feedback
