---
issue: 135
status: to-close
wiki: [[skills]], [[agents]]
note: Context diet sprint. Same pattern as #130 and #134, applied to wa-close, wa-validate and wa-autopilot.
created: 2026-12-09
---

## Context / Decisions

Builds on #130 (`wa-scout`, `wa-git`, partial `Read:`) and #134 (wa-scout facts → session BRIEF, wa-pr-writer at delivery).

- **wa-close: one wa-git per task, continued with SendMessage.**
  - First message: take it (lock `--keep-state`, task branch, stacking).
  - Hands back for the review (wa-validate), the gate and retest lines: those stay in the session.
  - Second message: commit, land, cleanup, sprint landing, next branch.
  - Returns one-line receipts. Any stop (conflict needing a design call, dirty tree) goes back to the session, which asks.
- **wa-git runs wa-commit-split itself** during the land when `commit.steps: on` (subagents can spawn subagents: `Agent` in wa-git's `tools:`). Receipt: `#135 landed · 4 steps` or `#135 landed · steps fallback: <reason>`. wa-commit-split rewrites history, wa-git pushes and merges.
- **wa-verifier runs `git diff <base>...<branch>` itself.** wa-validate passes base, branch and `git diff --stat`, never the hunks. Same for `/wa-review` through wa-validate.
- **wa-autopilot**:
  - Plans (step 3): one wa-scout per task, all in one message. The session writes each BRIEF and the waves, as in #134.
  - One wa-git per task, continued with SendMessage: setup (lock, worktree, seed, stacking), then delivery (commit, push, PR with wa-pr-writer's text, worktree removed) or blocked (push, lock freed). A wave's wa-gits run in parallel.
  - Test branch (step 9): the last round's wa-git.
- `Read:` lines: `git`, `steps` leave wa-close; `git`, `pr`, `phrasing`, `how-it-works` leave wa-autopilot. wa-close keeps `pr` and `shots` (it matches shots to the body).
- The wiki step of wa-close stays as is: #137 moves it.
- Budgets: wa-close ≤ 1 200 (at 1 219 now: git steps leaving bring it under), wa-autopilot ≤ 1 200, wa-git ≤ 800.

## Acceptance criteria

- `/wa-close` on one `to-test` task: the session never reads `reference/git.md` nor `steps.md`; wa-git appears as one agent resumed by SendMessage, not one per step.
- With `commit.steps: on`, the landing receipt names the step count or the fallback reason; the session makes no wa-commit-split call.
- wa-validate's message to wa-verifier holds no diff hunk, only base, branch and the stat list; findings still cite `file:line`.
- A merge conflict needing a design call stops the close; the session asks with the files named.
- `/wa-autopilot` on 2 independent tasks: 2 wa-scouts in one message, then 2 wa-gits in parallel; both tasks end `to-test` with a draft PR.
- A blocked task in autopilot: its lock is freed, the card goes back to Todo, the other task of the wave still delivers.
- `scripts/context-report` on a `/wa-close` run shows ≥ 30% less context added than on a comparable run before the change.
- `scripts/lint-skills` green.

## Implementation

stacked on: wa/134-lighten-wa-code-and-wa-feedback @ d5a7d9c

- wa-verifier runs `git diff <base>...<branch>` itself; wa-validate and wa-review pass base, branch, `--stat` only. wa-validate drops `git` from Read; its round end and test branch go through wa-close's wa-git.
- wa-git jobs: `land` · `branch` · `commit` · `publish` · `close` · `sprint` · `test-branch`; optional `worktree`, `remove`. Autopilot setup = `branch` + worktree + `claim coding`; close take = `branch` + `claim keep-state`. `publish ready` / `blocked`. `test-branch` options `fixes`, `dirty: worktree`, `delete`, name + base. `Agent` in tools: spawns wa-commit-split. Receipt `#<n> landed <where> · 4 steps` or `· steps fallback: <reason>`.
- wa-close: one wa-git per task: `branch` (take) → validate, gate, retest in session → `close` → wa-pr-writer (after the split: pr-check reads it) → `publish ready`. Sprint landing → job `sprint`; session reads pr.md + steps.md only on that path. Read drops git, steps; keeps pr, shots. 960 words.
- wa-autopilot: step 3 one wa-scout `Brief` per task in one message, session writes BRIEFs + waves; one wa-git per task (setup, then deliver or blocked); test branch via last wa-git. BRIEF fields + payload written in the skill (no `/wa-code` pointer). Read drops git, pr, phrasing, how-it-works. 1 114 words.
- Cut to fit wa-git 799/800: the explicit "never `checkout -b` + push a board branch" line (git → Task branch still says it), stack/sprint receipt examples.
- build ✅ · cargo 805/807: `sibling_branch_copies_and_a_merged_task_file_change_no_task` (fails on main), `a_pushed_delivery_shows_at_once_and_survives_a_restart` (flaky, passes alone).

## Review

Round validation (from stack point, + autofix), 4 verifier passes:
- 🟠 [correctness] Moving fixes step 4 (task file `## Feedback` / criteria) had no owner, `test-branch` inputs missing → fixed: wa-git returns `moved <sha> → <branch>`, session writes step 4; sprint + task branches passed.
- 🟠 [correctness] wa-git `free` on a `keep-state` take reset to Todo → fixed: `keep-state` → plain `board release <n> coding`.
- 🟠 [correctness] `branch.per_task: false` landing lost → fixed: nothing to land, skip Cleanup.
- 🟠 [correctness] wa-pr-writer had no repo root → fixed: new **Repo root** input; autopilot passes the worktree, wa-close the main checkout.
- 🟡 Split not gated on `commit.steps: on` → fixed. 🟡 wa-validate resumes missing inputs → fixed: resumed wa-git reuses earlier inputs. 🟡 wa-close fix-move ordering → fixed: before step 2. 🟡 haiku judged conflicts → fixed: wa-git stops on every conflict, session judges, resumed → continue + rebuild.
- Round 2: wa-git budget cuts had dropped rules (`{tasks}` repo-root relative, run-from/stop-on-failure, fetch before temp worktree, one-line Return, `fields failed: <field>: <error>`) → restored. 🟡 wa-autopilot restated round-end → cites it, deltas only. 🟡 wa-close writer repo root → main checkout.
- Round 3: 🟡 Publish edited an existing PR without body file → fixed: edit only with a body file.
- Rebased onto #134's close (one mechanical conflict in agents/wa-git.md: #134 publish fixes kept in #135's job layout). wa-git tools `[Bash, Read, Agent]` (Write unused).
- Verdict: clean. wa-git 794/800.

## Verification

manual validation — not run by agent. Live `/wa-close` (steps on, conflict stop) and `/wa-autopilot` (2 tasks, one blocked) runs needed, plus `scripts/context-report` ≥ 30%.

## Feedback
