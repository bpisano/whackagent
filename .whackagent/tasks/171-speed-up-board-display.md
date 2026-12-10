---
issue: 171
status: todo
wiki:
note: Render /wa-board and place new tasks by script; wa-backlog only for explicit sort and proposals.
created: 2026-12-10
---

## Context / Decisions

- A `wa-backlog` pass after one `/wa-task` cost ~22k tokens and moved nothing.
- `scripts/wa-backlog render`: prints the **Task list** component (sections per state, sprint blocks, `⛔`, `🔒`, size icons, sprint lines) from `board list` or the `files` backlog. Next pick computed the same way (top unblocked `todo`).
- `scripts/wa-backlog place <ids>`: new tasks placed by rules, no agent: next to their sprint's tasks, below their blockers, else bottom of `todo`.
- `/wa-board` and the end of `/wa-task` use the script. `wa-backlog` agent kept for judgment only: `/wa-task` with no argument (explicit sort), YAGNI, split, cancel, title tightening.
- Both backends (`files`, `board`).
- `scripts/test-wa-backlog` like the other test scripts.

## Acceptance criteria

- `/wa-board` → same Task list as today, no agent spawned.
- `/wa-task` on a new idea → task placed and list printed, no `wa-backlog` agent.
- Task blocked by another → placed below its blocker.
- Sprint task → placed inside its sprint block.
- `/wa-task` with no argument → `wa-backlog` agent runs, proposals as today.
- `scripts/test-wa-backlog` green on both backends; `lint-skills` green.

## Implementation

## Review

## Verification

## Feedback
