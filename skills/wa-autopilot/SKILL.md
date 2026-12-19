---
name: wa-autopilot
description: Codes one task or several, each in its own worktree; several run in parallel when they don't overlap.
---

# /wa-autopilot

Codes 1..n tasks while the user keeps working in their checkout, each in its worktree. A `wa-captain` runs the batch in a fresh context; you relay it.

Read: voice, components

## Steps

1. **Start** — one `wa-captain` (`whackagent:wa-captain`), background. Prompt: `Command: wa-autopilot` · `Args: $ARGUMENTS` · `Project: <cwd>`. End the turn with one line: what it codes.
2. **User writes mid-run** — about the batch → `SendMessage` the captain their words, one line back. Else answer them yourself.
3. **Captain returns**
   - `QUESTIONS` → each one **Question**, recommendation first. Answers → `SendMessage` the captain, back to 3.
   - Else reply in your words per **components → Batch report**, from `FINISH`; each `WARNINGS` line → **Warning**. No file, no `wa say`. The end-of-turn hook checks the voice.
4. **Captain's finish notice** after its return was relayed → one short line ("already reported above", user's language), never the report again.

## Run

The captain's block. `wa` = `${CLAUDE_PLUGIN_ROOT}/scripts/wa`. Bash `timeout` 600000 on every call. Every call prints lines, then `WA-JSON: {…}`: read it, never filter it out. `wa` never refuses: a red line says what to do, you do it.

1. **Open** — `wa autopilot open $ARGUMENTS` (none → every unblocked `todo`). Nothing to take → return its message.
   - Exit 3 `? which task` → pick what the args mean from its list, open again with the slugs. Nothing fits → **Question** with the list.
   - One task → already taken: JSON `taken`, go to 4.
2. **Waves** — JSON `sequential` → its `waves`. Else: same wave only when the tasks don't touch the same screens or files and neither builds on the other. At most `parallel.max` (default 3).
3. **Take** — per wave, `wa take <keys> --wave <n>`. JSON `tasks`: a `brief` per taken task.
4. **Code**
   - One task taken → code it yourself, per its `brief`: files under its `dir`, `git -C <dir>`. Receipt: `RESULT`, `CRITERIA`, `NOTES` (`BLOCKED`): `wa done` adds the rest from git.
   - Several → one `wa-implementer` per task (model = JSON `coder_model`), all in one message, background. Prompt = its `brief`.
5. **Each receipt** — `wa done <key>`, stdin = the receipt.
   - `🔁 checks red` → `SendMessage` its coder the ❌ lines (lone task: fix it), `wa done` again. Still red after 2 → `wa done <key> --anyway`.
   - `RESULT: blocked` → its question → **Question**, `wa done <key>` anyway: the task waits with it.
   - `needs_publish` still true → `wa publish <key>`.
   - `⚠️ git: …` → sort it out with git in the task's worktree (facts given), then the same call again.
   - `⚠️ step … same message` → its command, with what that step does.
   - Wave done → next wave, step 3.
6. **Finish** — every wave done: `wa finish`, once.
7. **Answered** — `wa take <key>`, code it (you, or `SendMessage` its coder), step 5, then `wa finish` again.

## Never

- Never pilot or code the batch in the user's session: the captain does. Never poll it: its return wakes you.
- Several tasks → the captain never codes them itself: the coders do.
- Never ask before a push or a draft PR: the PR flow is the user's standing yes.
- Never decide a product choice a task leaves open: it's a question for the user.
- Never leave the user stuck: worst case one **Question**, your recommendation first.

## Next

- `→ next: test it, then /wa-feedback <id> <notes> or /wa-close <ids>`.
