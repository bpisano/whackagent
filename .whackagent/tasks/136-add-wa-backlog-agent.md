---
issue: 136
status: todo
wiki: [[skills]], [[agents]]
note: Context diet sprint. Backlog reading, ordering and the Task list move out of the session.
created: 2026-12-09
---

## Context / Decisions

Builds on #130 (agents pattern, partial `Read:`).

- **New agent `wa-backlog`**, `model: sonnet`: ranking and title tightening need judgment.
- **It does the mechanical backlog work**, for any backend (store rules read by the agent):
  - reads the board: tasks, blockers, sprints, locks;
  - applies the order: blocker above what it blocks, sprint as one block;
  - tightens titles and summaries breaking **voice → Titles** (slug never moves);
  - returns the **Task list** ready to print.
- **It flags, never decides**: cancel, split, defer. Returns them as proposals. The session asks the user (product call), then sends the answer back by SendMessage; wa-backlog applies it.
- **Callers**:
  - wa-task: the whole **Prioritization** block moves to wa-backlog.
  - wa-pitch: ordering of the created tasks.
  - wa-board: list + next pick come from wa-backlog; the skill prints them. `store` leaves its `Read:` line.
  - Not wa-draft: one create, one line, nothing to gain.
- Budget: wa-backlog ≤ 800 words. wa-task loses its Prioritization block.

## Acceptance criteria

- `/wa-board`: the session never reads `reference/store-*.md`; one wa-backlog Agent call returns the Task list and the next pick.
- `/wa-task` on a new task: wa-backlog places it below its blockers, inside its sprint block, and the printed Task list shows that order.
- A todo task wa-backlog judges speculative comes back as a cancel proposal; the session asks, and the task is canceled only on yes.
- A title breaking **voice → Titles** comes back tightened on the board; its slug and branch are unchanged.
- `/wa-pitch`: created tasks come back ordered by sprint, blockers first.
- Same results on the `files` backend: backlog file reordered, Task list printed.
- `scripts/lint-skills` green: wa-backlog ≤ 800 words, wa-task and wa-board under budget.

## Implementation

## Review

## Verification

## Feedback
