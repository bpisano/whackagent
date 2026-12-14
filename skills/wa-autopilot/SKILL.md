---
name: wa-autopilot
description: Codes one task or several, each in its own worktree by its own agent, in parallel when they don't overlap.
model: sonnet
---

# /wa-autopilot

Codes 1..n tasks while the user keeps working in their checkout. `wa` runs the plumbing and the gates (states, worktrees, checks, task file, PRs, test branch, report). You pilot: waves, one coder agent per task, questions at the end.

Read: voice, components

`wa` = `${CLAUDE_PLUGIN_ROOT}/scripts/wa`. Bash `timeout` 600000 on every call: it builds, it returns when done. Every call prints what to show, then `WA-JSON: {…}`: read it, never filter it out (no `grep -v`). Exit 1 = stop, the message says why and what to run.
Exit 4 `🔧 repair` → one `wa-repair` (model sonnet), prompt = its WA-JSON, other tasks go on. `REPAIRED` → run its `AGAIN`. `STUCK`, or exit 4 again on that task → **Question**.

## Steps

1. **Open** — `wa autopilot open $ARGUMENTS` (no argument → every unblocked `todo`). Show its lines. Nothing to take → its message, stop.
   - Exit 3 `? which task` → pick from its list what the user means (title, summary, sprint, this conversation), open again with the slugs or sprint. Best fit, no question: ask only when nothing fits.
2. **Waves** — JSON `sequential` → its `waves`. Else cut them:
   - Same wave only when the tasks' `## Design` files (else their criteria's screens) don't overlap and neither builds on the other. Any doubt → next wave.
   - A task after every task in its `after`. At most config `parallel.max` (default 3) agents at once.
3. **Take** — per wave, `wa take <keys> --wave <n>`. JSON `tasks`: `brief` per taken task, skipped ones dropped.
4. **Code** — one `wa-implementer` (model = JSON `coder_model`) per taken task, all in one message: they run in parallel, the message returns when the wave is done. Never `run_in_background`: a turn ended early kills them. Prompt = its `brief`. Keep each `agentId`.
5. **Each receipt**:
   - `RESULT: blocked` → keep its question for the end. `wa done <key>`, stdin = the receipt: the task waits with its question.
   - Done → `wa done <key>`, stdin = the receipt, `=== REPORT ===`, then its **components → Report**. `⛔ checks red` → `SendMessage` the coder the ❌ lines, again.
   - `stop at report` → fix the prose, again.
   - `needs_publish` → *Draft PR*.
6. **Questions** — every wave done, each kept question → **Question** (`AskUserQuestion`), recommendation first. Answer → `wa take <key>`, `SendMessage` its coder the answer, back to 5.
   - No answer (user away) → the task keeps its question: `/wa-autopilot <id>` asks it again.
7. **Finish** — `wa finish`, once. Write your reply to `{reports}/autopilot-reply.md`: its output minus `WA-` lines, per **components → Batch report**. `wa say <file>` → reply = its output. `⛔ output not shown` → rewrite per the ❌ lines, again.

## Draft PR

One `wa-pr-writer` (model sonnet), mode `draft`, folder = JSON `dir`, inputs = JSON `writer`. Then `wa publish <key> --title <t> --body-file <f>`. `stop at pr-check` → `SendMessage` the writer the ❌ lines, again.

## Never

- Never read or edit the plugin's own files (`${CLAUDE_PLUGIN_ROOT}`), never offer to. A `wa` failure that isn't the task's code (tooling, plugin bug) → one line in the report, the task stays where it is, go on with the others: not a question.
- Never ask before a push or a PR (draft, edit, ready): the project's PR flow is the user's standing yes. `wa` publishes, you go on.
- Never write code, never read the diff: the coders do, `/wa-close` reviews.
- Never decide a design point a task leaves open: it's a question for the user.
- Never commit, push, merge or touch git state yourself: `wa`. Never the task file, backlog or a report.
- Never more agents at once than `parallel.max`.
- Never end the turn while a coder runs, never schedule a wakeup or poll: its end wakes you.

## Next

- Test on the test branch, then `/wa-feedback <id> <notes>` or `/wa-close <ids>`.
