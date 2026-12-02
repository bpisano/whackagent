---
issue: 12
status: todo
wiki: [[tui]]
note: Grilled 2026-12-02 with the TUI rewrite + conventions split.
created: 2026-12-02
---

## Context / Decisions

- Right panel from 102 columns, title "Agents" on the tabs row, starts under the nav bar.
- One line per agent: icon, title (white for question/blocked, secondary for running), project name in its color at right. Sorted questions → blocked → running, blank line between groups, no labels.
- An autopilot shows once with its progress (`2/3`).
- `⇥` moves focus board ↔ panel; ↵ opens that conversation.

## Acceptance criteria

- Agents of all projects listed, sorted as above.
- Autopilot with 3 workers = one line `2/3` when one is done.
- Below 102 columns the panel is hidden, board full width.

## Implementation

## Review

## Verification

## Feedback
