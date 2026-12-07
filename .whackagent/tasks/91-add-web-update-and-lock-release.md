---
issue: 91
status: todo
wiki: [[tui]], [[architecture]]
note: Sprint Web board. Proto: [[protos/web-board]] · https://claude.ai/artifact/MyYudsNHb61ThQpLj5NMBQ
created: 2026-12-07
---

## Context / Decisions

- Update line (from #87) gets an `Update` link: runs `claude --bg /wa-update` in that project, like `↵` on the TUI update row. While the job runs the link becomes `updating…` with the spinner. Line hidden once a task `Update whackagent to <v>` exists, like the TUI.
- Abandoned lock (red lock icon): click the icon → `release <n> <phase>` at once, no confirm, like `R` in the TUI. Card stays in its state. Tooltip `Release lock`.
- Lock held elsewhere but not abandoned (gray) → not clickable.
- Both through POST endpoints on the #86 server, Host/Origin check applies.

## Acceptance criteria

- Project behind the installed plugin → `whackagent 0.31 is out. Update`; click → `updating…` with spinner, job starts in that project.
- Update job done → line gone.
- Hover a red lock → `Release lock`; click → lock released, icon back to the task's state icon.
- Gray lock → no pointer, click does nothing.

## Implementation

## Review

## Verification

## Feedback

