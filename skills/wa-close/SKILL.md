---
name: wa-close
description: Finishes tested tasks: reviews them if needed, updates the wiki, commits, lands each branch.
---

# /wa-close

Lands tested tasks, blocker first: review if missing, wiki, commit, PR, branch.

Read: voice (User style, Tics, Learning), pr (Screenshots), how-it-works (Check), shots (Upload), components (Warning, Question, Task list, Findings, Branch line, Landing, Glossary rows, Next), tasks (Config and paths, States, Ids, Sprints), pr-flow (When, Forced, Files), store

## Steps

1. **Resolve** the set (**tasks → Ids**): ids, lists, ranges, or a sprint name → its `to-test` + `to-close` tasks. No arg → most recent `to-close`, else `to-test`.
   - Order: blockers first, stack order, then backlog.
   - Not coded (`draft` to `coding`), `done`, `canceled` → dropped, said. Set empty → stop.
   - Stacked on a blocker neither in the set nor closed (PR ready, merged, `done`) → not closed, **Landing** `⛔`.
   - Test branch holds `fix(#n)` commits, #n in the set → before step 2, spawn the first task's `wa-git` (step 3 inputs), job `test-branch`: sprint branch, the set's task branches, board order, `fixes`: their shas, oldest first. Its `branch` job follows. Each `moved <sha> → <branch>` → write **git → Sprint test branch → Moving fixes** step 4 to #n's task file. `⛔` / `⚠️` lines → **Landing**.
2. **Each task in order**, steps 3–12. A task stops (findings, conflict, failure) → tasks stacked above it not closed, named under its **Landing** `⛔`. Independent tasks go on.
3. **Take it** — one `wa-git` per task (first task: the step 1 one, if spawned), job `branch`: repo root, `<n>` or key, backend, `branch.*`, sprint, task file, `${CLAUDE_PLUGIN_ROOT}/reference/`, `board` → claim `keep-state`. Note its `agentId`: every later job of the task → `SendMessage`. `branch.per_task: false` (local flow) → stay.
   - Echo its line: the base it names is the task's base.
   - `skipped` → task stops, say why. `stop … dirty` → **Warning**: carry over, stash or stay? Pick → same job with it. `stop … conflict` → **Question**, files named.
4. **Review** `to-test` → run **wa-validate** with the `wa-git` `agentId`, scope = cumulative diff.
   - Findings open → task stops, back to `to-test` (its step 5), findings numbered under **Landing** `⛔`.
5. **Check nothing moved** — `to-close`: `git diff --stat` against the state `## Review` recorded. Changed → **wa-validate**, scope = delta.
6. **Wiki** → *Wiki*, before commit.
7. **Retest** — per implementer `BEHAVIOR:` line (**wa-validate** step 4): **Landing** `⚠️ retest #<id> : <line>`. No line → none, even if code moved.
8. **Gate** — local flow + `close.strategy: merge` (no PR gate) → **Warning** + `ok?`, wait. No → task stops at `to-close`, wiki pages left in tree.
9. **Land** — `SendMessage` the `wa-git`, job `close`: task file, base, paths (`## Implementation`, *Wiki* `PAGES:` paths, `{conventions}/glossary.md` when `GLOSSARY:` rows, task file: `files` PR flow → left out, **pr-flow → Files**), type, `close.*`, `commit.*`, `build.command`, `pr_language`.
   - `landed` → next. `steps fallback: <reason>` → **Landing** `⚠️`.
   - `stop … conflict` → judge it. Mechanical (both sides kept) → resolve, `git add`, resume `close`; build + tests red → design call. Design call → **Question**, files named, task stays `to-close`. `stop … dirty` / `unmerged` → **Question**, say what would be lost.
   - PR flow, or local flow + `close.strategy: pr` → *PR text*. `gh` fails (local flow) → say so, branch kept.
   - Local flow + `close.strategy: nothing` → **Landing** `⚠️`: branch kept, PR is yours.
   - Failure before push (`board`) → lock held: say so. User leaves it → `release <n> coding --reason "<what failed>"`.
   - PR flow: never wait for a merge. User merges bottom-up; **pr-flow → Reconcile** does the rest.
10. **Set `done`** — local flow, per **store** (backlog line keeps `· <Sprint>`). PR flow: never (**pr-flow → Reconcile**).
11. **Sprint complete?** Its last task closed (PR flow: merged) → *Sprint landing*.
12. **Next branch** — local flow, when `branch.per_task` + `commit.auto_commit_after_validation` + `branch.checkout_next`:
    - top unblocked `todo` → same `wa-git`, job `branch` with its key. **Branch line**, **Next** `/wa-code <n>`.
13. **Report** — one **Landing** for the set. Rows from *Wiki* → one **Glossary rows** (**voice → Learning**).

## Wiki

One `wa-wiki`, mode `close`, every time: repo root, `{wiki}`, `{conventions}`, `compress_wiki`, task file, diff range (base `..HEAD` + tree), report path. Never read wiki pages yourself.
- `PAGES: none` → silent. Pages and glossary left in tree, committed at step 9.
- `RESULT: question` → its **Question**. Answer → `SendMessage` the same agent.
- `GLOSSARY:` rows kept for step 13.

## PR text

Subagents, `agentId` kept per task:

1. **Write** — one `wa-pr-writer`, mode `close`, its inputs handed in, repo root = main checkout, out file `{reports}/<key>/pr-body.md`. Returns title, body with `<!-- shot:<id> -->` markers, `SHOTS:`.
2. **Shoot** — `SHOTS:` not empty + **pr → Screenshots** applies → one `wa-screenshot` with that request.
3. **Swap** → **shots → Upload** step 1.
4. **Publish** — the task's `wa-git`, job `publish`, `ready`: title + body file, base (local flow: `close.target`), PR number. New PR, `files` PR flow → `pr: <n>` in the task file (**pr-flow → Rounds**). Failed on pr-check lines (**how-it-works → Check**) → resume the writer with them, publish again.
5. **Attach** → **shots → Upload** steps 2–3. Never blocks.

## Sprint landing

Sprint complete per **tasks → Sprints**.

- PR flow → complete only once the last PR merges: 🏁 line only, the next `/wa-close` or `/wa-board` proposes the sprint PR.

Then:

1. Show its 🏁 line (**components → Task list**).
2. **Question**: apply `close.strategy` to the sprint branch onto `close.target`; alt = keep the branch, user ships it.
   - PR flow → always a PR onto `branch.base` (**pr-flow**).
   - Sprint PR title + body: read then only `${CLAUDE_PLUGIN_ROOT}/reference/` `pr.md` (Titles, Body), `steps.md` (Sprint PR) for `Changes`.
3. Last task's `wa-git`, job `sprint`: sprint branch, `ship` on yes, else `keep`, title + body file when it opens a PR. It deletes the sprint test branch either way.

## Never

- Never land a task the verifier never saw, or with open findings.
- Never close from the sprint test branch, never merge from it.
- Never commit, push, merge or delete a branch yourself: the task's `wa-git`.
- PR flow: never `gh pr merge`, never set `done`, never close the issue, never delete the branch.
- Never resolve a design-call conflict, never `--abort` one unasked. Mechanical: files only, `wa-git` continues.
- Never touch a branch or sprint outside the set.
- Never delete a branch whose work isn't elsewhere, or one with an open PR. Never a remote branch unless asked.

## Next

- Local flow → `→ next: /wa-board`.
- PR flow → `→ next: merge <first PR to merge URL>`.
- Nothing closed, a task stopped on findings → `→ next: /wa-feedback <id>`.
