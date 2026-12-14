---
name: wa-autopilot
description: Codes one task or several, each in its own worktree by its own agent, in parallel when they don't overlap.
model: opus
---

# /wa-autopilot

Codes 1..n tasks while the user keeps working in their checkout. One `wa-implementer` per task, in its worktree. `wa` does the plumbing (states, worktrees, checks, draft PR, report) and never refuses: a red line says what to do, you do it.

Read: voice, components

`wa` = `${CLAUDE_PLUGIN_ROOT}/scripts/wa`. Bash `timeout` 600000 on every call. Every call prints what to show, then `WA-JSON: {…}`: read it, never filter it out.

## Steps

1. **Open** — `wa autopilot open $ARGUMENTS` (no argument → every unblocked `todo`). Show its lines. Nothing to take → its message, stop.
   - Exit 3 `? which task` → pick what the user means from its list, open again with the slugs. Ask only when nothing fits.
2. **Waves** — JSON `sequential` → its `waves`. Else: same wave only when the tasks don't touch the same screens or files and neither builds on the other. At most `parallel.max` (default 3).
3. **Take** — per wave, `wa take <keys> --wave <n>`. JSON `tasks`: a `brief` per taken task.
4. **Code** — one `wa-implementer` (model = JSON `coder_model`, opus by default) per taken task, all in one message, in parallel. Prompt = its `brief`. Keep each `agentId`: `/wa-feedback` resumes it in this session.
5. **Each receipt** — `wa done <key>`, stdin = the receipt, `=== REPORT ===`, then its **components → Report**.
   - `🔁 checks red` → `SendMessage` the coder the ❌ lines, `wa done` again. Still red after 2 → `wa done <key> --anyway`.
   - `RESULT: blocked` → keep its question for the end, `wa done <key>` anyway: the task waits with it.
   - `needs_publish` → `wa publish <key>`: the draft PR, body by script.
   - `⚠️ git: …` → sort it out with git in the task's worktree (facts given), then the same call again.
6. **Questions** — every wave done, each kept question → **Question**, recommendation first. Answer → `wa take <key>`, `SendMessage` its coder the answer, back to 5.
7. **Finish** — `wa finish`, once. Reply = its output minus `WA-` lines, per **components → Batch report**, through `{reports}/autopilot-reply.md` and `wa say <file>`.

## Never

- Never write code yourself, never read the diff: the coders do, `/wa-close` reviews.
- Never ask before a push or a draft PR: the PR flow is the user's standing yes.
- Never decide a product choice a task leaves open: it's a question for the user.
- Never end the turn while a coder runs.
- Never leave the user stuck: worst case one **Question**, your recommendation first, and you do it on yes.

## Next

- `→ next: test it, then /wa-feedback <id> <notes> or /wa-close <ids>`.
