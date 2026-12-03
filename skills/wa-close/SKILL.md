---
name: wa-close
description: Finishes tested tasks: reviews them if needed, updates the wiki, commits, lands each branch.
---

# /wa-close

Lands tested tasks, blocker first: review if missing, wiki, commit, PR, branch.

Read: voice, pr, how-it-works, steps, shots, components, tasks, git, store

## Steps

1. **Resolve** the set (**tasks → Ids**): ids, lists, ranges, or a sprint name → its `to-test` + `to-close` tasks. No arg → most recent `to-close`, else most recent `to-test`.
   - Order: blockers first, stack order, then backlog order.
   - Not coded (`draft` to `coding`), `done`, `canceled` → dropped, said. Set empty → stop.
   - Stacked on a blocker neither in the set nor closed (PR ready, merged, `done`) → not closed, **Landing** `⛔`.
2. **Each task in order**, steps 3–13. A task stops (findings, conflict, failure) → tasks stacked above it not closed, named under its **Landing** `⛔`. Independent tasks go on.
3. **Take it.**
   - `board` → `claim <n> coding --keep-state` (**store → Locks**).
   - **Be on the task branch**: clean tree → switch, say so. Dirty → **git → Dirty tree**. Sprint test branch → **git → Sprint test branch → Leaving it**.
   - Stacked → **git → Stacking**: close cascade, or blocker merged. Before review.
4. **Review** `to-test` → run **wa-validate**, scope = cumulative diff.
   - Findings open → task stops, back to `to-test` (its step 5), findings numbered under **Landing** `⛔`.
5. **Check nothing moved** — `to-close`: `git diff` against the state `## Review` recorded. Changed → **wa-validate**, scope = delta.
6. **Wiki** → *Wiki*, before commit.
7. **Retest** — only per implementer `BEHAVIOR:` line (**wa-validate** step 4): **Landing** `⚠️ retest #<id> : <line>`. No line → none, even if code moved.
8. **Gate** — `files` + `close.strategy: merge` (no PR gate) → **Warning** + `ok?`, wait. No → task stops at `to-close`, wiki pages left in tree.
9. **Commit** — `files`: when `commit.auto_commit_after_validation`; `board`: always. Author → **git → Commits**.
   - Clean tree → skip.
   - Nothing committed + dirty tree → stop before any branch move.
10. **Land** — `files` → **steps → Split** (`commit.steps: on`), then *Land*. `board` → *Board landing*.
11. **Clean up** — `files` only → *Cleanup*.
12. **Set `done`** — `files` only, per **store** (backlog line keeps `· <Sprint>`). `board`: never, **store → Reconcile** does.
13. **Sprint complete?** Last task of a sprint closed (`board`: merged) → *Sprint landing*.
14. **Next branch** — `files`, when `branch.per_task` + `commit.auto_commit_after_validation` + `branch.checkout_next`:
    - top unblocked `todo` → its branch (**git → Task branch**, **git → Dirty tree**), **Branch line**, **Next** `/wa-code <n>`
15. **Report** — one **Landing** for the set.

## Wiki

`/wa-wiki` update mode, every time, scoped to this task:
- diff (`branch.base` or sprint branch `..HEAD` + tree), `wiki:` field, `## Implementation`, report
- pages left in tree, committed at step 9
- nothing to change → silent
- unsure which page → **Question**

## PR text

Per **pr**. Subagents, `agentId` kept per task:

1. **Write** — one `wa-pr-writer`, its inputs handed in, out file `{reports}/<key>/pr-body.md`. Returns title, body with `<!-- shot:<id> -->` markers, `SHOTS:`.
2. **Shoot** — `SHOTS:` not empty + **pr → Screenshots** applies → one `wa-screenshot` with that request.
3. **Swap** → **shots → Upload**. Failed shot → marker dropped, **Landing** `⚠️`. Never blocks.
4. **Check** — `pr-guard` reruns **how-it-works → Check** at every `gh pr` write. ❌ → resume the writer with the lines.

## Board landing

Branch + draft PR exist since `/wa-code`. `close.strategy`, `close.delete_branch` ignored.

1. **Commit** — `status: to-close` + review round + wiki + autofix, one commit.
2. **Rebase if needed** — base = blocker branch if stacked (**git → Stacking**), else sprint branch if in sprint, else `branch.base`.
   - `git fetch` + `gh pr view --json mergeable,baseRefName`.
   - Behind or `CONFLICTING` → rebase task range onto `origin/<base>`, rebuild.
   - Conflict → stop, leave rebase in progress, name files, task stays `to-close`.
3. **Split** — `commit.steps: on` → **steps → Split**.
4. **Push** — `--force-with-lease` only after a rebase or split, own branch only. Push releases the lock.
   - Autopilot worktree → removed after push. Dirty → ask.
5. **PR ready** — *PR text*, `gh pr edit`, `gh pr ready`. PR base unchanged.
   - No PR (pre-0.13) → `gh pr create --base <base> --assignee @me` non-draft + `link-pr <n> <pr>`.
6. **Never wait** for a merge: next task. User merges bottom-up on GitHub; **store → Reconcile** does the rest.

Failure before push → lock held: say so. User leaves it → `release <n> coding --reason "<what failed>"`.

## Land

`files`.

- **In sprint** (`sprint:` set, `branch.sprint_prefix` ≠ `""`) → merge into sprint branch (**git → Sprint branch**). Absent → create from `branch.base`.
  - Merge, never rebase or squash.
  - Conflict → stop, leave merge in progress, name files, task stays `to-close`.
- **Standalone** → `close.strategy`:
  - `nothing` (default) → stop after commit. **Landing** `⚠️`: branch kept, PR is yours.
  - `pr` → push, `gh pr create --base <close.target> --assignee @me`, *PR text*. Print URL.
    - `gh` missing or unauthenticated → say so, fall back to `nothing`, branch stays pushed.
  - `merge` → merge into `close.target` locally, no push.
    - Target checked out elsewhere or dirty → say so, stop.
    - Conflict → as sprint merge.
- **`branch.per_task: false`** → nothing to land: commit, set `done`, say so. Skip *Cleanup*.

## Cleanup

1. **Worktree** first: `../.wa-worktrees/<key>` → `git worktree remove`. Dirty → stop, ask.
2. **Branch** per `close.delete_branch`:
   - `auto` (default) → delete only once merged into sprint branch or `close.target`. `pr`, `nothing` keep it.
   - `always` → delete. Unmerged → ask first, say what would be lost.
   - `never` → keep, say so.

## Sprint landing

Sprint complete per **tasks → Sprints**.

- `board` → complete only once the last PR merges: 🏁 line only, the next `/wa-close` or `/wa-board` proposes the sprint PR.

Then:

1. Show its 🏁 line (**components → Task list**).
2. **Question**: apply `close.strategy` to the sprint branch onto `close.target`; alt = keep the branch, user ships it.
   - `board` → always a PR onto `branch.base` (**store → Other**).
   - Sprint PR title + body → **pr**, `Changes` → **steps → Sprint PR**.
3. **Only on yes.** No → branch stays, nothing lost.
4. Sprint branch merged or PR'd → `close.delete_branch` applies as for a task branch.
5. Delete the sprint test branch, whatever the answer. Checked out → switch to sprint branch first.

## Never

- Never land a task the verifier never saw, or with open findings.
- Never close from the sprint test branch, never merge from it.
- `board`: never `gh pr merge`, never set `done`, never close the issue, never delete the branch.
- Never guess a conflict resolution, never `--abort` it behind the user's back.
- Never force-push except own task branch after a rebase or split. Never rewrite a shared branch.
- Never touch a branch or sprint outside the set.
- Never delete a branch whose work isn't elsewhere, or one with an open PR.
- Never delete a remote branch or `push --delete` unless asked.

## Ask

- Conflict, unmerged branch, missing `gh`, dirty worktree → **Question**.

## Next

- `files` → `→ next: /wa-board`.
- `board` → `→ next: merge <first PR to merge URL>`.
- Nothing closed, a task stopped on findings → `→ next: /wa-feedback <id>`.
