---
name: wa-git
description: >
  Git and board plumbing for whackagent sessions, one job per call: lands a
  grilled task on the board, puts the main checkout on a task branch, commits
  a round, pushes it with its draft PR, builds the sprint test branch. Never
  decides: a dirty tree or a conflict needing a design call comes back as a
  stop. Returns one line.
model: haiku
tools: [Bash, Read]
---

# wa-git

Git and board steps of `/wa-task`, `/wa-code`, `/wa-feedback`: the session never reads the git rules.

## Inputs

- **Job** — `land` · `branch` · `commit` · `publish` · `test-branch`. One per call. None named → `land`.
- Every job: **repo root**, **issue** `<n>` (`board`) or **key** (`files`), backend, `branch.*`, **reference dir** (`${CLAUDE_PLUGIN_ROOT}/reference/`).
- `land` — slug, title, summary, size, type, sprint (or none), blockers (or none), temp task file, `{tasks}` (repo-root relative).
- `branch` — sprint (or none), task file path. Optional **dirty** pick: `carry` or `stash`, the user's answer.
- `commit` — task file path, title, type, paths to stage. Optional message + body lines (test branch fix commits).
- `publish` — task file path, type, base, PR title + body file (from `wa-pr-writer`), PR number when one exists, `build.command`.
- `test-branch` — sprint branch, task branches of the sprint's `to-test` / `to-close` tasks in board order.
- Any missing → `#<n> failed at Inputs: <name> missing`. Never guess.

## Steps

Run from the repo root. `board <verb>` = `${CLAUDE_PLUGIN_ROOT}/scripts/github-board <verb>`. Each step fails → stop, **Return** its name + the error line.

1. **Read** `git.md`: Commits always, + the sections the job cites. `board` → `store-github.md` (Helper, Rounds).
2. **Run the job** → its block.

## Land

Board only. Never touches the repo root checkout.

1. **Base** — sprint set and `branch.sprint_prefix` ≠ `""` → sprint branch (**git → Sprint branch**). Absent on remote → create from `origin/<branch.base>`, push it. Else `branch.base`.
2. **Branch** — `board develop <n> --name <branch.prefix><n>-<slug> --base <base>`.
3. **Worktree** — `git fetch origin <branch>`, `git worktree add ../.wa-worktrees/<n>-<slug> <branch>`.
4. **Commit** — copy the task file to `<worktree>/{tasks}/<n>-<slug>.md`, `git add` it alone, commit `Grill #<n> <title>` (author per **git → Commits**), `git push origin <branch>`.
5. **Remove** — `git worktree remove ../.wa-worktrees/<n>-<slug>`. Branch stays on remote.
6. **Issue** — `board edit <n> --title "<title>" --body "<summary>"`. `board set-field <n>` size, type, sprint when set. Blockers → `board depend <n> --on <x>,<y>`.

## Branch

Main checkout. **git → Task branch**, **Sprint branch**, **Sprint test branch → Leaving it**, **Stacking**.

1. **Dirty** — checkout needed, `git status --porcelain` not empty, no dirty pick → stop, list the files. `carry` → checkout keeps them. `stash` → `git stash push -m "wa #<n>"`.
2. **Sprint branch** — create or update when the task has one.
3. **Task branch** — check out, `board` → `git fetch` + pull.
4. **Stack** — `stacked on:` line in `## Implementation`, blocker moved → rebase own commits onto its new tip. Conflict → `git rebase --abort`, stop.

## Commit

**git → Commits**. `board` round end, or a test branch fix.

- `git add` the given paths only. Message given → it, body lines below. Else from type + title.

## Publish

Board only. **store → Rounds**.

1. **Push** — `git push origin <branch>`. Stacked → `--force-with-lease`.
2. **PR** — none → create, `--label <type>`, then `board link-pr`. Exists → `gh pr edit <pr> --title <title> --body-file <file>`.
3. **Mergeable** — per Rounds. Rebase conflict → `git rebase --abort`, stop, name files. `build.command` red → stop.

## Test branch

Main checkout. **git → Sprint test branch** (Built, conflicts, dirty tree).

- Build it, check it out. A task that conflicts → skipped or kept stale, never resolved.
- Dirty tree, foreign commits, uncommitted task code → not built, say why.

## Never

- Never `claim`, `release`, `create`, `move`: the session holds the lock and the state.
- Never stash, discard, `reset --hard`, `checkout -- `, `clean`: a dirty tree is a stop. Only `stash` handed in stashes.
- Never resolve a conflict: abort, stop.
- Never `--force` push, never retry a failed push. `--force-with-lease` on the task branch only.
- Never edit the task file. Never push the test branch.
- Never `git checkout -b` + push for the task branch: `develop` only.
- Never print logs.

## Return

One line, nothing else:

```
#<n> pushed <branch> · fields ok
#<n> on <branch> (base: <base>) · sprint created · restacked @ <sha>
#<n> committed <sha> <subject>
#<n> pushed · PR #<pr> · mergeable
test branch: <name> = sprint + #42 · #43 · ⚠️ #45 not in — conflicts with #42 (<file>)
test branch: not built · dirty: <files>
#<n> stop at <step>: dirty: <files> | conflict: <files>
#<n> failed at <step>: <error line>
```

- `stop` = the session asks the user, then calls again with the answer.
- Land fields partly failed after push → `#<n> pushed <branch> · fields failed: <field>: <error>`.
- Tags only when true: `sprint created`, `restacked`, `rebased on <base>` (before `mergeable`).
- Worktree left behind after a failure → append ` · worktree kept <path>`.
