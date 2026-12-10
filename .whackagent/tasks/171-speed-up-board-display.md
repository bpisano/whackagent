---
issue: 171
status: to-test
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

stacked on: sprint/context-diet @ 1619795

- `scripts/wa-backlog render`: Task list from `board list` or the `files` backlog. Output `WARN:` / `LIST:` / `OFF BOARD:` / `NEXT:` + new `ALT:`; `LEGACY` / `BLOCKED:` alone. Exit 0 · 1 · 2. Labels English, skills translate (voice → Language added to wa-board, wa-task Read).
- `scripts/wa-backlog place <ids>`: in its state section, after sprint siblings, else bottom; never above an open blocker, never below a task it blocks. Board → `move`, skipped when in place; card not listed yet → `WARN`, left at bottom. Files → line rewritten from the task file.
- `github-board list --blockers`: `blockedBy` in the same GraphQL query, no REST per issue. `list --owners` claims carry `stale` (shared `stale()` with `claims`). `plane-board`: same, one relations call per open item.
- `scripts/wa_config.py`: `config_value` moved from wa-clean, shared.
- Decisions: Done = last 3; no Canceled section; OFF BOARD = project drafts + cards without Status; owner `host:/path/repo` → `host:repo`; stale = claim age > `WA_STALE_AFTER_HOURS`; sprint PR pick = complete sprint, branch on origin, no PR (`gh pr list --head`); board legacy not detected (not in list data), files legacy detected; ⇡ not rendered (no source, same as before).
- Skills: wa-board, wa-task, wa-pitch use the script. `wa-backlog` agent = explicit no-arg pass only, input "plugin root". README, CLAUDE.md Release line.

## Review

## Verification

- `scripts/test-wa-backlog` ✅ · `test-github-board` ✅ · `test-wa-clean` ✅ · `test-board-hook` ✅ · `lint-skills` ✅
- Real board: `wa-backlog render` 5.5 s, one `list`, ⛔ from GraphQL (#167 ⛔ #166, #170 ⛔ #167), sprint view ok. NEXT = `sprint PR Conventions` (`origin/sprint/conventions`: no PR, not in main, all tasks done) → real leftover?
- `cargo test` 806 ✅, 1 ❌ pre-existing (`sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`)

## Feedback
