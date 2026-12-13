---
issue: 216
status: todo
wiki: [[tui]]
note: "Split from #211. Proto: exp/workspaces-proto tui/examples/proto.rs"
created: 2026-12-13
---

## Context / Decisions

- One navigation model for every screen: a back stack of views. `esc` pops it (after clearing a selection first).
- Cursor kept per list, by item id (task number, workspace id, entry id), never by index: coming back lands on the same item even if the list moved.
- Keys same everywhere per object type (task, workspace, entry): `↵` open, `⇥` next step, `espace` pick, `x` cancel/archive, `m` move, `o` open PR, `u`/`r` undo/redo (#218), `?` help, `jk` `{}` `gG`.
- Typed multi-select: the first pick sets the type; picking another type → status `sélection : tâches seulement`. `espace` never moves the cursor.
- Main screen: `←` `→` board ↔ inbox. `↑` on the board's first row → project tabs focused; `←` `→` / `[` `]` switch project; `↓` `↵` `esc` back to board.
- `⌃C` quits from anywhere: prompt, dialog, search, conversation. Never swallowed.
- Sprint Workspaces, parent #211. Decisions grilled 2026-12-13.
- Look reference: Rust proto `tui/examples/proto.rs` on branch `exp/workspaces-proto` (run: `cargo run --example proto`), HTML proto `.whackagent/wiki/protos/tui-workspaces.html`. Copy its layout, glyphs, spacing; never the fake data or its shortcuts in code structure.
- Keep `components/`, `theme/`, `terminal/` (PTY) as they are. Reuse validated looks (badges, plan tree, question style); change nothing the task doesn't name.

## Acceptance criteria

- Inbox cursor on #201 → `↵` → `esc` → cursor back on #201.
- In W15, cursor on an entry → open another view → `esc` → same entry.
- `espace` on a task then on a workspace → workspace not picked, status message shown; cursor did not move.
- `↑` on the board's first task → project tabs focused; `→` → next project.
- `⌃C` while the merge confirm is shown → TUI quits.
- `cargo test` green.

## Implementation

## Review

## Verification

## Feedback
