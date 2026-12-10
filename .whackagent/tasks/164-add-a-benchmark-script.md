---
issue: 164
status: todo
wiki:
note: Measure old vs new plugin before the Faster runs changes.
created: 2026-12-10
---

## Context / Decisions

- `scripts/bench <old-ref> [<new-ref>]`. Ref = tag or commit; no new ref → working tree. Each ref checked out in a git worktree, passed to `claude -p --plugin-dir`.
- Fixture in `scripts/bench-fixtures/`: small Python `todo` CLI (add, list, done, JSON on disk, pytest), `files` backend, commit split on, one grilled `todo` task: `Add due dates to todos` (`--due`, `list` sorted by due date, overdue marked).
- Run = fixture copied to a temp dir, config stamped with the ref's `whackagent_version`, then 3 steps in order, each `claude -p … --output-format json --permission-mode bypassPermissions --max-budget-usd <budget>`:
  1. `/wa-autopilot <id>`
  2. `/wa-feedback <id>` with a fixed note from the fixture: `Show overdue todos with a ! before the date`.
  3. `/wa-close <id>`.
- A step ending on a question is resumed (`--resume <session>`) with `ok, recommended`, max 3 times, then ❌ stuck.
- 1 run per ref by default, `--runs N`, `--budget` per step (default 5 USD).
- Quality: hidden acceptance tests kept outside the fixture (due dates + the feedback note), copied in after close, `pytest` → ✅/❌. Plus verifier finding count read from the run report. No LLM judge.
- Output: terminal table per ref and per step (tokens in, out, cache read, cache write, cost, duration), plus total, hidden tests, findings.
- Cache per version: results stored in `{reports}/bench/<plugin-sha>-<fixture-hash>.json`. A ref already benched is read from cache, not run. `--fresh` reruns. Working tree with changes → never cached.
- `files` backend: round end (`board` only) not measured. Accepted.
- Run first: gives the baseline for #165 to #169.

## Acceptance criteria

- `scripts/bench v1.1.0` → rows for v1.1.0 and the working tree: autopilot, feedback, close, total, each with tokens, cost, duration; plus hidden tests ✅/❌ and findings.
- Second `scripts/bench v1.1.0` → v1.1.0 read from cache, no `claude` run for it.
- `--fresh` → both refs rerun.
- `--runs 2` → two runs per ref, plus mean per ref.
- A step over `--budget` stops and shows `❌ budget`; the other runs go on.
- A step stuck on questions after 3 resumes → `❌ stuck`.
- After a run, the repo and the user's checkout are untouched; temp dirs and worktrees removed.
- Bad ref → error naming it, nothing run.

## Implementation

## Review

## Verification

## Feedback
