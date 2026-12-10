---
name: wa-board
description: Shows the backlog and the next step.
---

# /wa-board

Shows the backlog, points at one next move.

Read: tasks (Config and paths), voice (User style, Tics, Language), components (Warning, Cleanup, Question, Next), pr-flow (When)

## Steps

1. **Read config** (**tasks → Config and paths**).
2. **List** — `${CLAUDE_PLUGIN_ROOT}/scripts/wa-backlog render [<arg>]`, from repo root. Arg = type or sprint. No agent.
   - `LEGACY` → `→ next: /wa-update`, stop. `BLOCKED:` → print it, stop.
3. **Show**, in order:
   - each `WARN:` as a **Warning** `⚠️ <line>`;
   - `board` → `${CLAUDE_PLUGIN_ROOT}/scripts/wa-clean shown`, from repo root (resets its totals): one **Warning** `⚠️ <item> <why>` per `kept`, `· <command>` when set, `⚠️ cleanup failed — <error>`, then a **Cleanup** line from `removed` (`freed`). Null → nothing;
   - `LIST:` as printed, headings, legend and states translated (**voice → Language**). Then `OFF BOARD:` when present.
4. **Next** — `NEXT:`, `ALT:` as the alt.
   - `sprint PR <sprint>` (PR flow) → **Question**: open it with `/wa-close` (**wa-close → Sprint landing**). Never open it here.

## Never

- Never suggest reprioritizing. User asks → `/wa-task` with no arg.
- Never change a task, branch or board here.

## Next

- One **Next** line, from `NEXT:` + `ALT:`.
