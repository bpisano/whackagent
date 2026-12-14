---
name: wa-close
description: Finishes tested tasks: reviews them if needed, updates the wiki, commits, lands each branch.
model: sonnet
---

# /wa-close

Lands tested tasks, blocker first: review if missing, wiki, commit, PR, branch. `wa` runs the plumbing and the gates (states, `done` inside the land commit, branch moves, fixups folded, Landing). You pilot: agents, the user's notes, conflicts, questions.

Read: voice, components

`wa` = `${CLAUDE_PLUGIN_ROOT}/scripts/wa close`. Bash `timeout` 600000 on every call: it builds, it returns when done. Every call prints what to show, then `WA-JSON: {…}`: read it, never filter it out (no `grep -v`). Exit 1 = stop, the message says why and what to run.
Exit 4 `🔧 repair` → one `wa-repair` (model sonnet), prompt = its WA-JSON, other tasks go on. `REPAIRED` → run its `AGAIN`. `STUCK`, or exit 4 again on that task → **Question**.

## Steps

1. **Split the arguments** — leading task refs (id, slug, title, range, sprint) = REFS. The rest = NOTES: the user's instructions for this close.
   - Unsure where REFS end → the shortest prefix that names a task.
2. **Open** — `wa open "<REFS>"`. Set in order + JSON. Exit 1 → show why, stop.
   - Exit 3 `? which task` → pick from its list the task the user means (title, summary, sprint, this conversation), open again with its slug. Two fit → **Question**, best first.
   - `fix_lines` → `moved` lines go to #n's `## Feedback`, `⛔` / `⚠️` lines to your reply.
3. **Each task in order**, steps 4–8. A task stops (findings, conflict, failure) → tasks stacked above it are not closed. Independent tasks go on. Several independent tasks → take each, then all their step 5 agents in one message, in parallel.
4. **Take** — JSON `per_task` → `wa take <key>`: a dirty tree rides along, never asked. NOTES say stash → `--stash`.
   - `stop … conflict … · in progress` (restack onto a blocker, or base) → resolve it, always: keep both sides, follow the blocker's latest code, `git add`, same `wa take` again. A stack never stops a close. Only a true product choice (two behaviors can't both stay) → **Question**, files named, recommendation.
5. **Review + Wiki** — in one message, in parallel: *Review* (task `review: needed` or `stale`; `fresh` → none) and *Wiki*.
   - Review fixed code → `SendMessage` the wiki agent the ✅ fixed lines: it re-checks its pages.
   - `--blocking` → wiki changes undone (changed pages restored, new ones deleted), the task goes back to test.
6. **Wiki answer** — its `PAGES` / `RESULT`, per *Wiki*.
7. **Gate** — JSON `gate` and NOTES don't already say land → **Warning** + `ok?`, wait. No → the task stops at `to-close`, wiki pages left in tree.
8. **Land** — `wa land <key> --wiki <pages> [--glossary]`, or `--wiki-none "<why>"` on `PAGES: none`. It checks the build, folds the feedback fixups into their steps, keeps the coder's steps. JSON `pr_flow` → same message: the *PR text* writer (Open's task `writer`), in parallel.
   - `⛔ build red` → one `wa-implementer` (model sonnet) fix mode with the ❌ lines, then land again.
   - `needs_split` (one commit too big to be a step) → one `wa-commit-split` (model sonnet), never in background: task file, `base`, `head`, `build`, `pr_language`, type, key. Same message: the writer's `wa-screenshot`, and every other task's split. Its end → `wa land <key> --split wa-split/<key>`, or `--split-fallback "<reason>"` on its `FALLBACK`. Steps rewritten → `SendMessage` the writer: history changed, rerun pr-check, `Changes` = the steps.
   - `stop … conflict … · in progress` → resolve it, always, same rule as *Take*, then same call again.
   - `stop … dirty: <files>` → they are the task's work: `wa land <key> --wiki … --include <files>`, no question. Name them in your reply.
   - `stop … unmerged` → **Question**, say what would be lost.
   - `needs_publish` → *PR text* (writer already done). `sprint_complete` → *Sprint landing*.
9. **Finish** — `wa finish`, once. Write your reply to `{reports}/close-reply.md`: its output minus `WA-` lines, the uncommitted files a task took along (one line), **Glossary rows** from *Wiki*, one line per NOTE (followed, or not and why), per **components → Landing**. `wa say <file>` → reply = its output. `⛔ output not shown` → rewrite per the ❌ lines, again.

## Review

1. One `wa-verifier` (model sonnet): `modules` = config `review.modules`, task file, Take's `review_pack`, `review.public_doc`, `archtest.command` when set, NOTES.
2. 🔴 / 🟠 and config `review.autofix` not `false` → one `wa-implementer` (model sonnet), fix mode: the findings, task file, conventions, build and test commands, NOTES. Then the verifier again, once (`SendMessage`). Still open → blocking.
3. Record — `wa reviewed <key> [--autofixed] [--blocking]`, stdin = one line per finding `<emoji> <path>:<line> — [<lens>] <problem> → <fix>`, fixed ones `✅ fixed · <path>:<line> — [<lens>] <problem>`. Clean → empty stdin.
   - `--blocking` → the task is back to test: no wiki, no land.

## Wiki

One `wa-wiki` (model sonnet), mode `close`: repo root, `wiki`, `conventions`, `compress_wiki`, task file, diff range (`<base>..HEAD` + tree), report path, NOTES.
- `PAGES: none` + its reason → `--wiki-none`. Pages and glossary rows stay in the tree, `land` commits them.
- `RESULT: question` → its **Question**. Answer → `SendMessage` the same agent.

## PR text

1. One `wa-pr-writer` (model sonnet), mode `close`, JSON `writer` handed in, NOTES. Started with *Land*. Returns title, body, `SHOTS:`.
2. `SHOTS:` not empty and config `pr_screenshots.mode` not `off` → one `wa-screenshot` with that request and `{wiki}/screenshots.md`, as soon as the writer returns (alongside a split). One per task, all in parallel: each its own simulators. Its base side was started at Open: it waits for it.
3. `wa publish <key> --title <t> --body-file <f>`: it attaches the shots. `stop at pr-check` → `SendMessage` the writer the ❌ lines, again.

## Sprint landing

**Question**: apply `close.strategy` onto `close.target`; alt = keep the branch. Yes → `wa sprint --ship` (PR needed → writer first, then `--title <t> --body-file <f>`). No → `wa sprint`.

## Never

- Never read or edit the plugin's own files (`${CLAUDE_PLUGIN_ROOT}`), never offer to. A `wa` failure that isn't the task's code (tooling, plugin bug) → one line in the report, the task stays where it is, go on with the others: not a question.
- Never ask before a push or a PR (draft, edit, ready): the project's PR flow is the user's standing yes. `wa` publishes, you go on.
- Never end on a stop with nothing to pick: every stop → a **Question** with a recommended way on, or the next tool call. Never "do it yourself".
- Never land a task the verifier never saw, or with open findings, whatever NOTES say.
- Never commit, push, merge, set `done` or delete a branch yourself: `wa` does.
- Never end the turn while an agent runs: its end wakes you.
- PR flow: never `gh pr merge`.
- Never leave a conflict unresolved: resolve, or ask on a true product choice.

## Next

- `finish` prints it.
