---
issue: 13
status: todo
wiki: [[tui]], [[skills]]
note: Grilled 2026-12-02 with the TUI rewrite + conventions split.
created: 2026-12-02
---

## Context / Decisions

- `space` toggles selection on a row; `esc` clears it. Footer shows `3 sélectionnées` and the actions.
- Actions act on the selection, else on the cursor row:
  - `s` sprint: text field (live sprint names completed) → `set-field <n> sprint`.
  - `a` autopilot: `claude --bg "/wa-autopilot #12,#13"`.
  - `g` grill: one `/wa-task` conversation per task.
  - `x` cancel: text field for the reason, then `cancel --reason`.
  - `n` new idea: text field → `/wa-draft`. `c` close: `/wa-close` on a to-close task.
- Text field sits above the toolbar; while open the toolbar reads `esc annuler · ↵ valider`.
- Everything goes through skills or the board helper, never a direct write.
- Look validated in `/wa-proto` first.

## Acceptance criteria

- Select 3 tasks, `s`, type "Login", ↵ → all three under sprint Login on the board.
- `x` with the field empty: ↵ does nothing; `esc` leaves without change.
- `a` on 2 selected launches one background autopilot with both ids.
- No selection: `g` grills the cursor row.

## Implementation

## Review

## Verification

## Feedback
