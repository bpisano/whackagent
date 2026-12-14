---
name: wa-close
description: Finishes tested tasks: reviews them if needed, updates the wiki, commits, lands each branch.
model: sonnet
---

# /wa-close

Lands tested tasks, blocker first: review if missing, wiki, commit, PR, branch. `flow` runs the plumbing (set, states, `done` inside the land commit, branch moves, Landing). You pilot: agents, the user's notes, conflicts, questions.

Read: voice, components

`flow` = `${CLAUDE_PLUGIN_ROOT}/scripts/wa-flow close`. Every `flow` call prints what to show, then `WA-JSON: {…}`. Exit 1 = stop, the message says why.

## Steps

1. **Split the arguments** — leading task refs (id, slug, title, range, sprint) = REFS. The rest = NOTES: the user's instructions for this close.
   - Unsure where REFS end → the shortest prefix that names a task.
2. **Open** — `${CLAUDE_PLUGIN_ROOT}/scripts/wa-solo close "$PWD" "<REFS>"`. Set in order + JSON. Exit 1 → show why, stop.
   - `fix_lines` → `moved` lines go to #n's `## Feedback`, `⛔` / `⚠️` lines to your reply.
3. **Each task in order**, steps 4–8. A task stops (findings, conflict, failure) → tasks stacked above it are not closed. Independent tasks go on.
4. **Take** — JSON `per_task` → `flow take <key> --dirty carry`, always: a dirty tree is normal, its changes are the task's work and ride along. Never ask about it.
   - NOTES say stash → `--dirty stash` instead.
   - `stop … conflict … · in progress` (restack onto a blocker, or base) → resolve it, always: keep both sides, follow the blocker's latest code, `git add`, same `flow take` call again. A stack never stops a close. Only a true product choice (two behaviors can't both stay) → **Question**, files named, recommendation.
5. **Review** — task `review: needed` or `stale` → *Review*. `fresh` → skip.
6. **Wiki** → *Wiki*.
7. **Gate** — JSON `gate` and NOTES don't already say land → **Warning** + `ok?`, wait. No → the task stops at `to-close`, wiki pages left in tree.
8. **Land** — `flow land <key> [--pages <paths>] [--glossary]`.
   - `needs_split` → one `wa-commit-split` (model sonnet): task file, `base`, `head`, `build`, `pr_language`, type, key. Then `flow land <key> --split wa-split/<key>`, or `--split-fallback "<reason>"` on its `FALLBACK`.
   - `stop … conflict … · in progress` → resolve it, always, same rule as *Take*, then same call again.
   - `stop … dirty: <files>` → they are the task's work: `flow land <key> --include <files>`, no question. Name them in your reply.
   - `stop … unmerged` → **Question**, say what would be lost.
   - `needs_publish` → *PR text*. `sprint_complete` → *Sprint landing*.
9. **Finish** — `${CLAUDE_PLUGIN_ROOT}/scripts/wa-solo finish "$PWD"`, once. Reply = its output as is, minus `WA-` lines, then the uncommitted files the task took along (one line), then **Glossary rows** from *Wiki*. NOTES you could not apply → one line each.

## Review

1. One `wa-verifier` (model sonnet): `modules` = config `review.modules`, task file, scope `<base>..HEAD` + tree, `review.public_doc`, `archtest.command` when set, NOTES.
2. 🔴 / 🟠 and config `review.autofix` not `false` → one `wa-implementer` (model sonnet), fix mode: the findings, task file, conventions, build and test commands, NOTES. Then the verifier again, once (`SendMessage`). Still open → blocking.
3. Record — `flow reviewed <key> [--autofixed] [--blocking]`, stdin = one line per finding `<emoji> <path>:<line> — [<lens>] <problem> → <fix>`, fixed ones `✅ fixed · <path>:<line> — [<lens>] <problem>`. Clean → empty stdin.
   - `--blocking` → the task is back to test: no wiki, no land.

## Wiki

One `wa-wiki` (model sonnet), mode `close`: repo root, `wiki`, `conventions`, `compress_wiki`, task file, diff range (`<base>..HEAD` + tree), report path, NOTES.
- `PAGES: none` → silent. Pages and glossary rows stay in the tree, `land` commits them.
- `RESULT: question` → its **Question**. Answer → `SendMessage` the same agent.

## PR text

1. One `wa-pr-writer` (model sonnet), mode `close`, JSON `writer` handed in, NOTES. Returns title, body, `SHOTS:`.
2. `SHOTS:` not empty and config `pr_screenshots.mode` not `off` → one `wa-screenshot` with that request.
3. `flow publish <key> --title <t> --body-file <f>`. `stop at pr-check` → `SendMessage` the writer the ❌ lines, again.

## Sprint landing

**Question**: apply `close.strategy` onto `close.target`; alt = keep the branch. Yes → `flow sprint --ship` (PR needed → writer first, then `--title <t> --body-file <f>`). No → `flow sprint`.

## Never

- Never end on a stop with nothing to pick: every stop → a **Question** with a recommended way on, or the next tool call. Never "do it yourself".
- Never land a task the verifier never saw, or with open findings, whatever NOTES say.
- Never commit, push, merge, set `done` or delete a branch yourself: `flow` does.
- Never `run_in_background` an agent: every agent in this turn.
- PR flow: never `gh pr merge`.
- Never leave a conflict unresolved: resolve, or ask on a true product choice.

## Next

- `finish` prints it.
