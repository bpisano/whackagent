---
issue: 190
status: to-test
wiki:
note: Prototype on branch `exp/run` (worktree `../.wa-worktrees/exp-run`). Bench numbers in the issue body.
created: 2026-12-11
---

## Context / Decisions

> Ship the scripted runner prototype from branch `exp/run`, cleaned up.

- `scripts/wa-run` drives `/wa-autopilot`, `/wa-feedback` and `/wa-close` as a state machine. Models answer in JSON only. The script writes every file except code, runs build and tests, and refuses to go on while something is red.
- One path per command: those 3 skills become thin (they run `wa-run`), their old step-by-step logic is deleted. `/wa-code` stays a skill: it talks with the user.
- Rebuild as one clean branch on `main`. `exp/run` sits on the old sprint test branch, with the canceled Faster runs PRs merged in: take only what the runner needs.
- Backends: `files` and `github` in this task. Plane → its own task, blocked by this one.
- Roles and models: planner opus, detailed bricks (`detail` per brick) · coder and implementer sonnet · verifier opus · triage, wiki, commit-split, pr-writer sonnet. Config `models.<role>` overrides.
- Feedback route: triaged files ≤ `steps.feedback_plan_files` (default 2) → coder direct, else planner first. No new triage bucket.
- Commit-split skipped by rule on the diff (`steps.split_min_files`, `steps.split_min_lines`), else the model returns steps and the script commits and builds each.
- Wiki returns pages; `compress_wiki: true` → the wiki is asked for compressed pages, `voice-check --ai` checks them.
- Findings on files no agent may edit (task file, reports, backlog, config) are capped at 🟡.
- New worktrees get their git submodules (`wa-worktree-seed`), from the main checkout's copy when present.
- Dropped from the prototype: the agent hook (`agent-hook`, PreToolUse forcing agents to the foreground): no background agents left in the runner.
- `agents/wa-implementer.md` frontmatter matches the runner default (sonnet).
- New config keys (`models.*`, `models.effort*`, `steps.*`) documented in `templates/config.md`; `/wa-update` sync keeps them.
- Bench stays: `scripts/bench`, fixtures `todo`, `bookmarks`, `bookmarks-big`.
- Glossary rows to add: **Runner** — `wa-run`, the script that drives autopilot, feedback and close · **Planner** — the agent that splits a task into detailed bricks before coding · **Route** — the path a feedback round takes: direct or planned.

## Acceptance criteria

- `scripts/bench <main sha> <branch sha> --fixture bookmarks --runs 3`: 3/3 tasks done, 20/20 hidden tests, quality ≥ 4.5, tokens below v1.1.0.
- Same with `--fixture todo`: 3/3 done, 12/12 hidden tests.
- `--fixture bookmarks-big`: the feedback prints `feedback route: planned`, task done, 22/22 hidden tests.
- On a dedicated GitHub test repo with its own board: `/wa-autopilot`, `/wa-feedback`, `/wa-close` on one task → issue `done`, its PR merged, nothing left locked.
- `/wa-autopilot`, `/wa-feedback`, `/wa-close` skill files only run `wa-run`: no step-by-step logic left in them.
- `/wa-code` works as before on `files` and `github`.
- A project with a git submodule: a new task worktree has it checked out, and the build passes.
- `compress_wiki: true` → wiki pages written compressed, `voice-check --ai` green.
- `scripts/lint-skills` and every `scripts/test-*` green (`test-archtest` aside if the local Swift toolchain still breaks it).
- README describes the runner, the models per role and the bench.

## Implementation

Imported from `exp/run`, runner and its deps only. wa-code, wa-task, wa-board stay as on main.

- Plumbing: `scripts/wa-build`, `voice-check`, `wa-round`, `wa-flow` + tests. `wa-plan next`, `files-board link-pr`, `wa-worktree-seed` submodules.
- Runner: `scripts/wa-run` + `test-wa-run`. Unused `scout` role dropped.
- Agents: new `wa-planner`, `wa-wiki`. `wa-implementer` (`model: sonnet`), `wa-verifier`, `wa-commit-split`, `wa-pr-writer`: json mode, builds through wa-build.
- Thin skills: `wa-autopilot`, `wa-feedback`, `wa-close` only run wa-run. `model:` dropped (no numbers back it).
- `wa-validate` deleted (no caller left). `wa-review` keeps the dispatch rules it borrowed.
- `reference/round.md`: wa-round jobs + lines. wa-update, wa-board, pr-flow cite it.
- `lint-skills`: thin skills skip `Read:`; `**wa-x → Section**` citations must resolve.
- GitHub backend: claim, branch from `board get`, draft PR + `link-pr` + `Closes #n`, keep-state review claim, ready never merge. Lock freed on halt, kept on WA-ASK. Plane stops, names #191. Fake board in `scripts/wa-flow-fixtures/github-board`.
- `compress_wiki`: wiki judge writes compressed, `voice-check --ai` per page, one retry, red page dropped with ⚠️.
- `templates/config.md`: `models.<role>`, `models.effort*`, `steps.*` documented; sync keeps user values.
- Bench: `scripts/bench`, `test-bench`, fixtures todo, bookmarks, bookmarks-big.
- README: runner section, models per role, bench table. Glossary: Runner, Planner, Route.
- Left out: agent-hook, bash-hook, context-report, wa-backlog, wa-scout, round-end.md, pr-check/pr-guard changes, context-diet skill rewrites.

Proof: lint-skills ✅ · clippy ✅ · cargo build ✅ · every `scripts/test-*` ✅ · cargo test 826/827 (`sibling_branch_copies…` fails on origin/main too).

## Review

## Verification

manual validation — not run by agent. Bench not run (tokens): yours.

## Feedback
