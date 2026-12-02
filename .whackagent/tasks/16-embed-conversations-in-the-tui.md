---
issue: 16
status: todo
wiki: [[tui]]
note: From /wa-proto TUI (v5): Enter opens the conversation inside the TUI.
created: 2026-12-02
---

## Context / Decisions

proto: [[protos/tui]] · https://claude.ai/artifact/7SyqsVVkDL2t5SmdREPb8G

- ↵ opens the conversation inside the TUI, under the nav bar. The legacy prototype left the TUI: AppleScript focus on the iTerm tab, or `claude attach` after restoring the terminal.
- Nav stays: logo, project (its color), `#n title` secondary, `⌃Z quitter` at the far right.
- Embedded pseudo-terminal: `portable-pty` for the process, `tui-term` / `vt100` to draw it. Resize follows the window.
- `⌃Z` detaches and returns to the board; it never kills the conversation. So every conversation the TUI starts is a `claude --bg` session and the PTY only runs `claude attach <job>`. Check that resuming an ended session can run as `--bg` (`--resume` + `--bg`); else find the workaround before coding.
- Interactive session owned by an iTerm tab: cannot get a second client → ↵ focuses that tab (legacy behavior).
- `⌃Z` is taken by the TUI: no Claude suspend from an embedded conversation. Accepted.
- Target resolution (which session, resume or new command) comes from #14.

## Acceptance criteria

- ↵ on a task with a live `--bg` session shows it under the nav bar; typing reaches Claude.
- `⌃Z` returns to the board; the agent still shows as running in the panel.
- ↵ again on the same task shows the same conversation, history intact.
- ↵ on an ended conversation resumes it embedded.
- ↵ on a session living in an iTerm tab focuses that tab; the TUI stays on the board.
- Resizing the window redraws the conversation at the new size.

## Implementation

## Review

## Verification

## Feedback
