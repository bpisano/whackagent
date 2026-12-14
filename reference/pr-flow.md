# PR flow

Every round pushed, one draft PR per task, `done` only on merge. Skills say `PR flow`; the rest is the local flow.

## When

- `board` → always.
- `files` → `git remote get-url origin` on `github.com`. No config key: never switched off.
  - No origin, or not GitHub → local flow: `close.strategy` merges, `/wa-close` sets `done`.
- `gh auth status` fails → `! gh auth login`, stop before any commit or push. Never fall back to the local flow. `board` scopes → **store → Other**.

## Forced

- `branch.per_task: true`.
- `commit.auto_commit_after_validation` ignored: every round commits.
- `close.strategy`, `close.target`, `close.delete_branch`, `branch.checkout_next` ignored. `/wa-close` → `round close` + `round publish --ready` (**round → Jobs**): PR ready, never merged.
- Never set `done`: merge does (**Reconcile**).

## Rounds

- **Every round ends with commit + push** on the task branch. **No push mid-round.** `board`: that push releases the lock.
- First round with no PR (first `/wa-autopilot`, or a task older than PR flow) opens a draft PR: `gh pr create --draft --base <base> --head <branch> --assignee @me` (`github`: `--label <type>`). Base: blocker branch if stacked (**git → Stacking**), else sprint branch, else `branch.base`. Title + body → **pr**.
  - Record it: `board` → `link-pr <n> <pr>`. `files` → `pr: <n>` in the task file.
- Every later round → same PR, body rewritten (**pr → Body**), `gh pr edit <pr> --body-file`. Never a second PR.
- PR ready + new round → `gh pr ready --undo` first.
- Then `gh pr view --json mergeable`. `CONFLICTING` → rebase on base, rebuild, `push --force-with-lease` (own task branch only). Design call needed → **Question**, files named, recommended side first.
- Always `git fetch` + pull first.
- Subagents get the task file path only.

## Files

`files` store under PR flow:
- No lock, no issue: backlog order and task files stay the truth, where `paths:` puts them.
- Round commit = code only. Task file and backlog never committed on the task branch.
- State set per **store** at once (`coding`, `to-test`, `to-close`). `done` / back to `todo` → **Reconcile**.
- PR body: no `Closes` line.

## Reconcile

`files` only (`board` → **store → Reconcile**). Plugin hooks run `${CLAUDE_PLUGIN_ROOT}/scripts/files-board reconcile`, origin on GitHub only:
- after `git push` (`wa-round` pushes: by itself), `gh pr merge|close` → that branch or PR
- session start → every task with `pr:`, background

| PR | task |
|---|---|
| merged | `done`, backlog line under Done |
| closed unmerged | `todo`, `pr:` dropped: next round opens a new PR |
| open | untouched |

- `done` / `canceled` tasks skipped.
- Failure → `<git-common-dir>/whackagent/reconcile.log`, deleted by the next good run. Read it, never guess. Fixed → `files-board reconcile --pr <n>`.
- Web merge → `done` at the next session.
