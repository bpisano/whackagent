---
issue: 167
status: to-test
wiki:
note: Script the simple wa-git jobs; start wa-pr-writer during the commit.
created: 2026-12-10
---

## Context / Decisions

- `scripts/wa-round commit|publish|take` replaces the simple `wa-git` jobs, same one-line return (`#42 pushed · PR #140 · mergeable`, `stop: …`).
- `commit`: task file + round paths, message from title + type.
- `publish`: fetch + pull, PR back to draft when ready, first round creates the draft PR + `link-pr`, later rounds edit it.
- `CONFLICTING` with a clean rebase: rebuild via `scripts/wa-build`, `push --force-with-lease` (own task branch). Real conflict → `stop`, files named.
- `publish` runs `pr-check` itself before creating or editing the PR (the `pr-guard` hook only sees `wa-round publish`): red → `stop` with the ❌ lines. Runs `board reconcile <n>` after the push (the post-tool hook won't see the push).
- `take`: lock + branch + worktree, no stack.
- `wa-git` agent kept for: stacking, close, test-branch, grill landing.
- `round-end.md`: `wa-pr-writer` launched in the same message as `commit` (it reads the diff against base, not the commit).
- Handles cases cleanly: dirty tree, no upstream, push rejected → fetch + rebase + retry once, lock exit 3/4, missing `gh` scope, PR missing on a later round.
- Builds on #166 (`scripts/wa-build`).
- `scripts/test-wa-round` like the other test scripts.

## Acceptance criteria

- Round end on a `board` task: commit, draft PR created or updated, card moves, no `wa-git` agent spawned.
- Bad PR body → `publish` stops with the pr-check ❌ lines, PR untouched.
- After `publish`, the card leaves `Coding` without waiting for the next session.
- Base moved, no conflict → rebased, rebuilt, force-pushed. Real conflict → `stop` with files named.
- `take` on a `todo` task → locked, branch and worktree created, same return as `wa-git` take.
- `scripts/test-wa-round` green; `lint-skills` green.

## Implementation

stacked on: wa/166-speed-up-build-runs @ a7fd327

- `scripts/wa-round` (stdlib Python, one line back; exit 0 done · 1 stop/failed · 2 usage/no board · 3 skipped). Spec in reference/round-end.md → Script, cited as `round`.
  - `take <folder> <n> --base <b> [--worktree p] [--claim coding|keep-state|none] [--dirty carry|stash]`: `board get`, busy elsewhere → `skipped: busy at <path>`, dirty main → stop, claim (3 → `skipped: 🔒`, 4 → `skipped: state`), checkout or worktree + seed. Failure after claim → lock released per Locks abort.
  - `commit <folder> <n> --title --type [--message] [--body]… [--remove] -- paths…`: given paths only; message `<prefix>: <title, verb dropped>` (verbs from tasks → Types); voice-check --human; no git email → stop.
  - `publish <folder> <n> --base --type [--pr] [--title --body-file] [--build] [--stacked] [--blocked q] [--remove]`: gh scope → find PR → pr-check before push (red → stop, PR untouched) → fetch + ff/rebase → `ready --undo` → push `-u` (rejected → rebase, retry once; stacked → `--force-with-lease`) → draft PR `--label` (github) + `link-pr`, or `gh pr edit` → `board reconcile <n>` (fail → tag + reconcile.log) → mergeable poll 10×3 s; CONFLICTING clean rebase → `wa-build build` + force-with-lease; real conflict → stop, files.
- take + publish board only (github, plane); commit any backend. Stacked / files tasks keep `wa-git` job `branch`.
- wa-git keeps: land, branch (stacked, files), publish (PR-ready from /wa-close), close, sprint, test-branch. Commit job + blocked publish removed.
- `--remove` on commit + publish (autopilot); dirty worktree → `worktree kept <path>`.
- round-end.md: wa-pr-writer in the same message as commit. Skills switched: wa-code, wa-feedback, wa-autopilot, wa-validate. store-github, build.md, how-it-works, README, CLAUDE.md Release line.
- "Base moved, no conflict" = GitHub CONFLICTING + clean local rebase (store-github → Rounds); MERGEABLE base drift not rebased.
- Worst case publish (30 s poll + 570 s build) can pass the 600 s Bash timeout.

## Review

## Verification

- `scripts/test-wa-round` 17/17 ✅ (temp HOME, bare remote + teammate clone, fake board + gh, real voice-check/pr-check/wa-build/seed, rejected push via pre-push hook)
- `test-wa-build` ✅ · `lint-skills` ✅ · build ✅ 35s
- `cargo test`: 1 ❌ pre-existing (`sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`)
- Unproven (real board / GitHub): card leaves Coding after reconcile, real `gh pr create` label + assignee + `link-pr`, `gh auth status` scope parsing (no `Token scopes:` line → passes), mergeable UNKNOWN → final, plane claim exit 3, writer reading uncommitted diff.

## Feedback
