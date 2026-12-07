---
issue: 90
status: todo
wiki: [[tui]], [[architecture]]
note: Sprint Web board. Proto: [[protos/web-board]] · https://claude.ai/artifact/MyYudsNHb61ThQpLj5NMBQ
created: 2026-12-07
---

## Context / Decisions

- Every task row has a checkbox, always visible.
- One task picked or more → a floating box appears, centered at the bottom of the window, stuck while scrolling. Same box as sprints (thin border, rounded corners), legend `<n> selected` in secondary.
- Inside: native buttons `Grill`, `Autopilot`, `Close`, `Add to sprint…`, `Cancel`, then a `Clear` link. Nothing picked → no box.
- Each button runs what the TUI key runs (`g`, `a`, `c`, `s`, `x`), through a POST endpoint on the #86 server.
- `Close` enabled only when every picked task is to-test or to-close (one `/wa-close` over the list), like the TUI.
- `Add to sprint…` and `Cancel` open a small field inside the box: sprint name / cancel reason, Enter confirms, Esc goes back.
- Selection clears after an action, and when switching project.

## Acceptance criteria

- Tick one task → box appears with `1 selected`; untick → box gone.
- Tick two to-test tasks → `Close` enabled; add a todo task → `Close` disabled.
- `Grill` with one draft picked → its grill starts like `g` in the TUI.
- `Autopilot` with two todo tasks → one autopilot job over both.
- `Add to sprint…` → field opens; type `Web board`, Enter → both tasks in sprint Web board, box closes.
- `Cancel` → reason field; Enter → tasks canceled with that reason; Esc → back to the buttons, nothing canceled.
- `Clear` → all unticked, box gone.
- Switch project → selection empty.

## Implementation

## Review

## Verification

## Feedback

