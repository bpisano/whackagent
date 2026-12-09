---
issue: 134
status: to-close
wiki: [[skills]], [[agents]]
note: Context diet sprint. Same pattern as #130 (wa-scout, wa-git, partial Read: line), applied to wa-code and wa-feedback.
created: 2026-12-09
---

## Context / Decisions

Builds on #130: `wa-scout`, `wa-git` and partial `Read:` sections exist there.

- **wa-scout explores, the session decides.** wa-scout returns facts only: files with line counts and useful ranges, what exists and must be reused, layers touched. ≤ 30 lines, each with a `file:line`, no proposal. The session writes the BRIEF (layout, bricks, tests, gaps) and the plan. It reads a file itself only to settle one precise point (one search, < 30 lines of output, as in #130). wa-scout stays an explorer: never writes the BRIEF.
- **wa-pr-writer writes the draft PR text** at delivery and rewrites it each round, as it does for wa-close. Input: task file + branch. Returns title + body path. No shots on a draft PR. `pr`, `phrasing`, `how-it-works` leave the `Read:` line of wa-code and wa-feedback.
- **wa-git in wa-code**: step 3 (checkout task branch, sprint branch if needed, pull), step 7 (commit, push, draft PR with wa-pr-writer's text, `link-pr`, mergeable check, mechanical rebase), step 8 (sprint test branch). Returns one line (`#134 pushed · PR #140 · mergeable`) or a stop that needs the user: dirty tree, conflict needing a design call. The session asks. `git` leaves the `Read:` line.
- **wa-feedback**, same split, no new decision:
  - wa-scout finds the code a note is about (rule from #130).
  - wa-git: step 2 (right branch, rebase of a stacked task), step 9 (commit, push, mergeable, test branch rebuild), test branch round commits.
  - wa-pr-writer rewrites the PR body.
- **Micro-fix stays inline** in the session: style module read once per session, minimal diff. Build and test output: only `tail -30` or the error lines, never the full log. #138 replaces this with `wa-build`.
- Budgets: wa-code, wa-feedback ≤ 1 200 words (wa-feedback is at 1 165).

## Acceptance criteria

- `/wa-code` on a medium task: the session never reads `reference/pr.md`, `phrasing.md`, `how-it-works.md` nor `git.md`; wa-scout, wa-pr-writer and wa-git appear as Agent calls.
- wa-scout's answer for the BRIEF is ≤ 30 lines, each with a `file:line`, and holds no layout or brick proposal.
- The BRIEF passed to wa-implementer has FILES, REUSE, BOUNDARIES, LAYOUT, GAPS filled.
- The first delivery opens a draft PR with a title and a body that pass `pr-check`, linked to the issue.
- A dirty tree at step 3 stops wa-git; the session asks the user, nothing is stashed or discarded.
- `/wa-feedback` with one micro-fix note: the fix is inline, and the session context gets at most 30 lines of build output.
- `/wa-feedback` with a note needing an implementer: wa-git commits and pushes, wa-pr-writer rewrites the PR body.
- `scripts/context-report` on a `/wa-code` run shows ≥ 30% less context added than on a comparable run before the change.
- `scripts/lint-skills` green.

## Implementation

stacked on: wa/130-lighten-wa-task-context @ 073682a

- wa-scout: two asks. `Question` (default, ≤ 5 lines) and `Brief` (task file in, ≤ 30 lines of FILES with line counts + ranges, REUSE, LAYERS, WIKI, each with `file:line`, no proposal).
- wa-code `## Brief`: session writes the BRIEF from scout facts; one Grep < 30 lines for a precise point, else SendMessage the scout.
- wa-pr-writer: `Mode` input `draft | close`. Draft runs after the round commit (pr-check diffs `<base>...HEAD`), no shots, steps off, full body rewrite each round.
- wa-git: one job per call: `land` (default, wa-task unchanged) · `branch` · `commit` · `publish` · `test-branch`. One-line receipt or `stop at <step>: dirty | conflict`. Never stashes unless the session passes the user's `stash` pick. Stacked rebase → `restacked @ <sha>`, session updates the record. Build before `--force-with-lease` after a CONFLICTING rebase.
- wa-code, wa-feedback: one wa-git kept by `agentId`. Round end = `status: to-test` → wa-git `commit` → wa-pr-writer `draft` → wa-git `publish`. Test branch = `test-branch`. wa-feedback notes: one Grep, else scout. Micro-fix output `tail -30` / error lines.
- Read lines: pr, phrasing, how-it-works, git out of both; voice, components, tasks partial.
- Budgets: wa-feedback 1 200/1 200, wa-code 885, wa-git 793, wa-scout 473, wa-pr-writer 590. README paragraph on the three agents.
- build ✅ · tests ✅ test-pr-check · cargo 805/807: `sibling_branch_copies_and_a_merged_task_file_change_no_task` (fails on main) and `a_pushed_delivery_shows_at_once_and_survives_a_restart` (flaky: passes alone twice). No Rust touched.

## Review

Round validation (from stack point, + autofix), 4 verifier passes:
- 🟠 [correctness] wa-feedback `publish` dropped PR title + task file; existing PR title never updated → fixed: shared sequence passes them, Publish runs `gh pr edit --title --body-file`.
- 🟠 [correctness] wa-feedback test branch round called wa-git with no spawn rule, inputs missing → fixed: spawn with full input set.
- 🟡 [correctness] `publish` lacked `type` for `--label` → fixed.
- 🟡 [style] wa-git Mergeable restated store → Rounds → fixed: cites it, keeps agent-only stops.
- 🟡 [structure] round-end sequence duplicated in wa-code and wa-feedback → fixed: new `reference/round-end.md` (store-github.md would pass 800 words), cited by both, listed in CLAUDE.md.
- 🟡 [correctness] wa-feedback missing "publish again" after pr-check → fixed (in round-end).
- Round 2: 🟠 `files` sprint task lost its test branch (round-end is board-only) → fixed: `test-branch` call in wa-code step 8 and wa-feedback step 9, any backend. 🟡 "Subagents get the task file path only" restored in round-end. 🟡 wa-code `plan clear` lost on `files` → fixed.
- Rebased onto #130's close (one mechanical conflict in agents/wa-git.md: both sides kept, #130 fixes applied to the job layout).
- Verdict: clean.

## Verification

manual validation — not run by agent. Live `/wa-code` + `/wa-feedback` runs needed for the agent-call, dirty-tree, micro-fix output and ≥ 30% context criteria.

## Feedback
