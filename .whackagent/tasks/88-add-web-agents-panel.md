---
issue: 88
status: todo
wiki: [[tui]], [[architecture]]
note: Sprint Web board. Proto: [[protos/web-board]] · https://claude.ai/artifact/MyYudsNHb61ThQpLj5NMBQ
created: 2026-12-07
---

## Context / Decisions

- Right column of the page: every session of every project, from the #86 snapshot. No `Agents` title.
- Groups in TUI order, separated by space only (wider than board sections, rows are denser): question, blocked, running, idle.
- One agent = project name small in its color above, then icon + title on one line. Icon lines up with the title, not the project.
- Title on one line, cut with `…`; full title as tooltip only when cut.
- Primary only when it needs you (question, blocked). Running, idle and sessions with no task: secondary. Idle: no icon.
- Sub-agents and autopilot batch tasks: tree under the parent (`├─` / `└─`, secondary), then their icon and text.
- Click the project name → opens that project in the board.
- Panel width: drag the divider between board and panel. 200 px min, board keeps 320 px. Double-click resets to 320 px. Width kept in `localStorage`. No divider in one-column layout.
- Loading → `Looking for sessions…`. None → `No sessions.`

## Acceptance criteria

- A session waiting on a question → top group, purple `?`, title primary.
- A running `/wa-code` session with a sub-agent → blue spinner, title secondary, sub-agent below on `└─` with its own spinner.
- An autopilot session → its batch tasks under it on `├─` / `└─` with `✗` / `✓` / spinner.
- Idle session → secondary, no icon, last group.
- Project name above each agent in its color; click `Mailbox` → board switches to Mailbox.
- Long title → one line ending in `…`; hover → full title. Short title → no tooltip.
- Drag the divider left → panel wider, titles less cut; reload → same width; double-click → back to 320 px.
- Window under 760 px → panel below the board, no divider.

## Implementation

## Review

## Verification

## Feedback

