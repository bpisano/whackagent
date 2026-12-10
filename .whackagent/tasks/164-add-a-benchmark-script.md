---
issue: 164
status: to-test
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

- `scripts/bench` (python3 stdlib): ref → temp detached worktree (removed in `finally`); no new ref → working tree (dirty → never cached, clean → worktree at HEAD, cached).
- Fixture `scripts/bench-fixtures/project/`: `todo.py` + pytest, `files` backend, `commit.steps: on`, `auto_commit_after_validation: true`, `close.strategy: merge` into main (code on main for hidden tests), `verify.mode: off`. Task id = slug `add-due-dates-to-todos`. Feedback note in `bench-fixtures/feedback.txt`.
- Hidden tests `bench-fixtures/hidden/test_due_dates.py`: 7; base fixture 6 ❌ 1 ✅; all ✅ on a throwaway reference impl.
- `claude -p` real shape (2.1.341, checked with 3 calls ≈ 0.70 USD): budget hit → `subtype: error_max_budget_usd`, `is_error`, exit 1, `usage` zeroed → tokens summed from `modelUsage`. Cost `total_cost_usd`, time `duration_ms`.
- Question = `AskUserQuestion` in `permission_denials` or last `result` line ends with `?` → `--resume` with `ok, recommended`, max 3, then ❌ stuck. Each call `--max-budget-usd` = step budget left.
- Failed step ends its run; hidden tests + findings still read. Findings = 🔴🟠🟡 lines in `{reports}/<key>.md` of the temp project, missing → not shown.
- Cache `{reports}/bench/<sha>-<fixture-hash>.json`, hash over all of `bench-fixtures`. `--runs N` > cached → only missing runs run.
- `claude` / `pytest` missing from PATH → error before any run.
- `scripts/test-bench` (fake `claude` + `pytest`), CLAUDE.md Release line.

## Review

## Verification

- `scripts/test-bench` 9/9 ✅ with fake `claude`: rows per ref + step, cache hit no call, `--fresh`, `--runs 2` mean, ❌ budget, ❌ stuck, repo + worktrees + temp dirs untouched, bad ref (also on real repo).
- build ✅ · `cargo test` 823 ✅, 1 ❌ pre-existing (`sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`, fails on base too).
- Not proven (real 3-step bench never run, ~15 USD/ref): skills finish unattended, autopilot writes the task report in the temp project, real turn end matches the question rule.

## Feedback
