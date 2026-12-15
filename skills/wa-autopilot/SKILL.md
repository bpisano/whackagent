---
name: wa-autopilot
description: Codes one task or several, each in its own worktree; several run in parallel when they don't overlap.
model: opus
---

# /wa-autopilot

Codes 1..n tasks while the user keeps working in their checkout, each in its worktree. One task → you code it. Several → one `wa-implementer` each, in parallel. `wa` does the plumbing (states, worktrees, checks, draft PR, report) and never refuses: a red line says what to do, you do it.

Read: voice, components

`wa` = `${CLAUDE_PLUGIN_ROOT}/scripts/wa`. Bash `timeout` 600000 on every call. Every call prints what to show, then `WA-JSON: {…}`: read it, never filter it out.

## Steps

1. **Open** — `wa autopilot open $ARGUMENTS` (no argument → every unblocked `todo`). Show its lines. Nothing to take → its message, stop.
   - Exit 3 `? which task` → pick what the user means from its list, open again with the slugs. Ask only when nothing fits.
   - One task → already taken: JSON `taken`, go to 4.
2. **Waves** — JSON `sequential` → its `waves`. Else: same wave only when the tasks don't touch the same screens or files and neither builds on the other. At most `parallel.max` (default 3).
3. **Take** — per wave, `wa take <keys> --wave <n>`. JSON `tasks`: a `brief` per taken task.
4. **Code**
   - One task taken → code it yourself, per its `brief`: files under its `dir`, `git -C <dir>`. Receipt: `RESULT`, `CRITERIA`, `NOTES` (`BLOCKED`): `wa done` adds the rest from git.
   - Several → one `wa-implementer` (model = JSON `coder_model`) per task, all in one message. Prompt = its `brief`.
5. **Each receipt** — `wa done <key>`, stdin = the receipt.
   - `🔁 checks red` → fix (you, or `SendMessage` its coder the ❌ lines), `wa done` again. Still red after 2 → `wa done <key> --anyway`.
   - `RESULT: blocked` → keep its question for the end, `wa done <key>` anyway: the task waits with it.
   - Draft PR: `wa done` publishes it. `needs_publish` still true → `wa publish <key>`.
   - `⚠️ git: …` → sort it out with git in the task's worktree (facts given), then the same call again.
6. **Questions** — every wave done, each kept question → **Question**, recommendation first. Answer → `wa take <key>`, code it (you, or `SendMessage` its coder), back to 5.
7. **Finish** — `wa finish`, once. Reply in your words per **components → Batch report**, from its output: no file, no `wa say`. The end-of-turn hook checks the voice.

## Never

- Several tasks → never code yourself: the coders do.
- Never ask before a push or a draft PR: the PR flow is the user's standing yes.
- Never decide a product choice a task leaves open: it's a question for the user.
- Coders running → end the turn with one line; their receipts wake you. Never poll files or processes.
- Never leave the user stuck: worst case one **Question**, your recommendation first, and you do it on yes.

## Next

- `→ next: test it, then /wa-feedback <id> <notes> or /wa-close <ids>`.
