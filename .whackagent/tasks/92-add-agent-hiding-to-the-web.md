---
issue: 92
status: todo
wiki: [[tui]], [[architecture]]
note: Sprint Web board. Proto: [[protos/web-board]] · https://claude.ai/artifact/MyYudsNHb61ThQpLj5NMBQ
created: 2026-12-07
---

## Context / Decisions

- Same hiding as the TUI (#72), from the web panel.
- Hover an agent → `×` at the end of its row. Click → hides the session and its whole tree (sub-agents, batch rows). No confirm. `×` on a sub-agent hides its parent.
- No multi-select of agents: one click is enough.
- Hidden sessions go to a folded `<details>` `Recent` at the bottom of the panel, like Done. Clicking a session there opens it (#89). No `×` there, no manual restore.
- Same store as the TUI: `~/.cache/whackagent/hidden.json`. Hiding in one hides in both.
- A hidden session with new activity (question, blocked, running) comes back on its own, like the TUI.

## Acceptance criteria

- Hover a running agent → `×` shows; click → agent and its sub-agents leave the list at once.
- `×` on a sub-agent row → parent and its whole tree hidden.
- After a hide → `Recent` folded at the panel bottom; unfold → hidden session listed, no `×`.
- Hide in the web → the TUI shows it under `Récents` too, and the other way round.
- Hidden session asks a question → back in the main list, gone from `Recent`.
- Nothing hidden → no `Recent`.

## Implementation

## Review

## Verification

## Feedback

