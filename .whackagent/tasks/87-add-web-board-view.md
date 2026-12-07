---
issue: 87
status: todo
wiki: [[tui]], [[architecture]]
note: Sprint Web board. Proto: [[protos/web-board]] · https://claude.ai/artifact/MyYudsNHb61ThQpLj5NMBQ
created: 2026-12-07
---

## Context / Decisions

- Draws the board from the #86 snapshot, as validated in the proto. Proto file = visual reference.
- Look: browser default font in monospace, CSS for layout only. Light and dark follow the system (`color-scheme`), no toggle.
- Text: two tones only, primary and secondary. No bold, no italic on task titles.
- Nav bar: `whackagent` left, sync state right (`synced 12 s ago`, `syncing…`).
- Sidebar: projects in `tabs.json` order, read-only. Each name in its project color (TUI palette, darker in light). Open project: color fill, white text, square corners. Last open project kept in `localStorage`. Under 760 px the sidebar goes above, in a row.
- Tasks: one row = checkbox, icon, title, PR link right (`#91`, native blue link). Checkboxes drawn, wired in #90.
- Order like the TUI: sprints first, each in a box (sprint name as legend, secondary), then loose tasks. Inside each, sections by step: to-close, to-test, grilling, coding, todo, draft. Space between sections, no label.
- Rows inside and outside a box line up: the box bleeds out by its padding.
- Title color: primary when it needs you (to-close, to-test, question, interrupted, abandoned lock), and while running. Secondary for the rest.
- Icons are bare SVG glyphs, no circle, TUI colors: `?` question, `✓` to-test, PR to-close, merge PR ready, `✗` blocked, braille spinner (TUI frames, 80 ms) running, `○` todo, pencil draft, `‖` interrupted, lock held elsewhere (gray) or abandoned (red), `↑` unpushed. Hover → state name or detail (`Blocked by #84`, `Locked on laptop-2 · 3 h`).
- Done: folded `<details>` at the bottom, rows aligned with the rest.
- Update line on top when the plugin is newer than the project stamp: text only here, the link comes in #91.
- States: loading (`Loading tasks…`), error (`Can't read the board.` + cause + Retry), empty (`No tasks yet.`).
- Layout: board and the right column (agents in #88) side by side; one column under 760 px.

## Acceptance criteria

- Open the page → sidebar lists projects in TUI tab order; open one is filled with its color, white text.
- Click `Mailbox` in the sidebar → its tasks show, `Mailbox` filled; reload → still `Mailbox`.
- A sprint shows as a box with its name; its rows line up with loose rows (checkbox, icon, title at the same x).
- Tasks of one step sit together, a gap between steps, no step label.
- A to-test task → green `✓`, title primary; a todo task → gray `○`, title secondary.
- A coding task → blue braille spinner animates; reduced motion on → it stays still.
- Hover a blocked task's `✗` → `Blocked by #84`.
- PR column shows `#79` as a blue link opening the PR on GitHub.
- `Done` folded; unfold → done rows aligned with open rows.
- System in dark mode → page dark, text readable, sidebar fill still white on color.
- `gh` signed out → `Can't read the board.` with a Retry button.

## Implementation

## Review

## Verification

## Feedback

