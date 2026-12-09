---
issue: 136
status: to-close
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

stacked on: wa/130-lighten-wa-task-context @ 073682a

- `agents/wa-backlog.md` (new, `model: sonnet`, tools Bash/Read/Edit). Modes: `list` (wa-board, read only, type/sprint filter), `prioritize` (wa-task, focus ids + `explicit`), `place` (wa-pitch, order only). Loads store file, tasks.md, voice Titles, components Task line/Task list. Orders: blocker above, sprint one block. Defers and re-sizes itself; cancel, split, sprint change → `PROPOSE:`; undecidable slot → `ASK:`. Tightens titles/summaries, slug and branch never move. Applies yes answers sent by SendMessage.
- Returns the printed Task list in `LIST:` (`BEFORE:` on explicit run): components.md stays the only shape source.
- `skills/wa-board`: list, reconcile.log `WARN:`, legacy check and next pick come from wa-backlog. `store` out of `Read:`. wa-clean stays in the skill. Next-pick rules moved into the agent's `## Next pick`.
- `skills/wa-task`: steps 7–8 → **Backlog pass** (agent call, one Warning + `ok?` per `PROPOSE:`, answers in one SendMessage, print `LIST:`). `## Prioritization` gone. 1225 → 973 words.
- Split on yes: agent creates `draft` children; `todo` children come back as `WRITE:` (need grill + wa-git landing), session writes them, sends `placed <ids>`.
- `skills/wa-pitch`: step 9 → one wa-backlog `place` call.
- README: wa-task paragraph names the third agent.
- Build: green (lint-skills clean, clippy, cargo build).
- Tests: 806 passed, 1 failed `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task` (date-bound fixture, unrelated, no Rust touched).

## Review

Round validation · base 073682a · LENSES style ✓ elegance ✓ structure ✓ correctness ✓
- 🟡 agents/wa-backlog.md: todo/draft rule for split children dropped → fixed (judged from task file)
- 🟡 agents/wa-backlog.md: split parent fate unset → fixed (`· parent → canceled|umbrella` on PROPOSE)
- 🟡 agents/wa-backlog.md: `place` tightened titles → fixed (tighten in `prioritize` only)
- 🟡 agents/wa-backlog.md: "worker", "issues" glossary words → fixed
- 🟡 skills/wa-pitch: ordering rule restated → fixed (deleted)
Re-verify: clean. Autofix files: agents/wa-backlog.md, skills/wa-pitch/SKILL.md.

## Verification

manual validation — not run by agent (`verify.mode: off`). Acceptance criteria checked by reading only.

## Feedback
