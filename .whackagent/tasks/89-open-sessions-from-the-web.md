---
issue: 89
status: todo
wiki: [[tui]], [[architecture]]
note: Sprint Web board. Proto: [[protos/web-board]] · https://claude.ai/artifact/MyYudsNHb61ThQpLj5NMBQ
created: 2026-12-07
---

## Context / Decisions

- Click a task title or an agent title → same as `↵` in the TUI, but in the terminal, never embedded in the page.
  - Session in the foreground of a terminal → bring its iTerm / Terminal tab to front (`actions/terminal_tab.rs`).
  - Background session → new terminal tab running `claude attach <job>`.
  - No session yet for the task → `claude --bg`, job linked to the task (`links.json`), then attach it in a new tab.
- The page calls a POST endpoint; the server runs the existing `actions/` code. Host/Origin check from #86 applies.
- Failure → message in the page (one line, top of the board), same text as the TUI error.
- Embedded conversation in the page (xterm.js + PTY): out of scope.

## Acceptance criteria

- Click a task whose session runs in an iTerm tab → that tab comes to front.
- Click a task whose session runs in the background → a new terminal tab opens attached to it.
- Click a todo task with no session → a new terminal tab opens on a fresh session; the task now shows that session in the agents panel.
- Click an agent title → same rules for that session.
- `claude` missing from PATH → error line in the page, nothing opens.
- POST from another origin → 403, nothing runs.

## Implementation

## Review

## Verification

## Feedback

