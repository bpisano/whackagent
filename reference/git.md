# Git

Commits and branches.

## Commits

- **Author = this machine's git config**, read before each commit (`git config user.name` / `user.email`).
  - Plain `git commit` / `git merge`. Never `--author`, `-c user.*`, `GIT_AUTHOR_*`, `GIT_COMMITTER_*`.
  - Never cached or stored in config: author = whoever runs the command.
- **Message** = `<prefix>: <task title, verb dropped>` (`fix: crash on map zoom`). Prefix from type (**tasks → Types**); no type → `feat:`. Rounds keep it. Close with `commit.steps: on` → rewritten as build steps (**steps**). `voice-check --human` (**voice → Readers**).
- **Never Claude.** No `Co-Authored-By`, no "Generated with", no 🤖 — commits and PRs (**pr → Body**).
- Email unset → stop, ask `! git config --global user.email you@example.com`. Never invent one.

## Dirty tree

Before any checkout:
- attended → **Warning**: carry over, stash or stay? Never move uncommitted work silently.
  - recommend: building a test branch → stay; leaving one → carry over to task branch.
- autopilot → skip, say so.

## Task branch

Only when `branch.per_task: true` (`board`: always).

- Name = `<branch.prefix><key>` → `wa/add-apple-login`, `wa/42-add-apple-login`.
- `board` → exists since the grill. Never create or rename it. Name from `board get <n>` → `branch` (else by prefix: `git branch -a --list '*<prefix><n>-*'`).
- Fork point = sprint branch when the task has a sprint and `branch.sprint_prefix` ≠ `""`, else `branch.base` (`current` = where you are).
- Exists → check out. Absent → create from fork point (fetch first if remote).
- Attended rounds: main checkout.
- Echo: `branch: wa/42-add-apple-login (base: sprint/login-refacto)`.

## Sprint branch

`<branch.sprint_prefix><kebab(sprint)>` → `sprint/login-refacto`.

- Created from `branch.base` when first needed, else updated.
- Only closed tasks (`/wa-close` merges them).
- `branch.sprint_prefix: ""` → off, tasks use `branch.base`.

## Sprint test branch

`<sprint branch>-test`. Local: every delivered task of the sprint, one launch.

- Never pushed, PR'd or forked from. Only commits: **Fix commits**.
- **Built** at the end of every round delivering a sprint task, main checkout:
  ```
  git checkout -B <sprint branch>-test <base>    # board: origin/<sprint branch>
  git merge --no-ff --no-edit <task branch>      # each to-test / to-close task, board order
  ```
  - `board` → merge `origin/<task branch>`.
  - Then check it out, even for one task.
  - Holds `fix(#n)` commits → no `-B`: merge the delivered branch on top, fixes kept.
  - Other commits (`git log --first-parent --no-merges <base>..<test>`) → don't rebuild. Attended: ask.
- `files` round left code uncommitted → stay on task branch, name the waiting tasks.
- Conflict → `git merge --abort`, never resolve there. Already in, fixes held → keep its old merge, `⚠️ #45 stale`. Else skip it, `⚠️ #45 not in — conflicts with #42 (<file>)`.
- Dirty tree → no build (**Dirty tree**).
- **Leaving it**: task command started there + clean tree → check out the task branch, no ask.
- Deleted when the sprint lands, never with unmoved fixes.
- `/wa-autopilot`: own variant, same rules → **wa-autopilot**.
- **Fix commits** — `/wa-feedback`, several tasks: `fix(#<n>): <what changed>`, n = owning task.
- **Moving fixes** — `/wa-close`, each `fix(#n)` with #n in the set, oldest first, clean trees. Others stay, **components → Landing** `⚠️`.
  1. On #n's branch: `git cherry-pick -n <sha>`, build + tests. Already there (`git cherry`) → skip.
  2. Green → `git commit -C <sha>`. Conflict or red → `git reset --hard`, next branch up #n's stack, in the set, never below the previous fix's. Not stacked → none.
  3. Nowhere → stop, nothing pushed, **Landing** `⛔ applies nowhere`.
  4. #n's `## Feedback`: subject + landing branch. Body `criteria:` lines → `## Acceptance criteria`.
  5. Scratch rebuild (**Built**, local task branches) + kept fixes: tree ≠ test tree (`git diff --quiet`) → `⛔`, stop. Equal → replaces the test branch.

## Stacking

Only `/wa-autopilot` creates a stack; attended commands warn instead. Every command maintains an existing one.

Blocker delivered but not landed → the dependent starts **from the blocker's branch**. Never a question.

- `files` → fork off blocker tip.
- `board` → in its worktree, `git rebase --onto origin/<blocker branch> <its base>`. Round-end push `--force-with-lease`. Draft PR `--base <blocker branch>`.
- Several blockers: chained → last one. Independent → first in board order, `git merge` the others. Conflict → skip, log.
- Nothing to stack on → skipped, `⛔ #12`.
- Record first line of `## Implementation`: `stacked on: <blocker branch> @ <sha>`.
- Review diff = from stack point, never from base.
- Blocker moves → next round rebases own commits onto its new tip, updates the record.
- **Close cascade** (`/wa-close`): blocker closed first. Each dependent → rebase own commits onto the blocker's close commit, update the record. PR base unchanged, every PR ready.
- Blocker merged → next round rebases onto real base, `board`: `gh pr edit --base`, drop the record.
