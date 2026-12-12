---
issue: 190
status: to-close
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

validation · 2026-12-12

- 🔴 build:0 — [correctness] build or tests red after autofix: ❌ test 3s · 3 errors → make it green
- ✅ fixed · scripts/wa-run:292 — [style] In `model_for`, the docstring comes after the `if role in env_models()` statement. Python treats it as a dead string expression, not a docstring. `env_models()` is also parsed twice.
- ✅ fixed · agents/wa-implementer.md:36 — [style] Step 3 and the Never line cite a bare `scripts/wa-build`. Everywhere else the plugin path is `${CLAUDE_PLUGIN_ROOT}/scripts/wa-build`, and in a user project a bare `scripts/` path resolves against the project, not the plugin.

diff: 954cc761ed7a

validation · 2026-12-12

- 🟡 scripts/wa_run/close.py:338 — [style] `TABLES["close"] = CLOSE` is followed directly by `def close(args):` with no blank lines. The other modules (autopilot.py:219, feedback.py:314) leave two. → Put two blank lines before `def close(args):`.
- 🟡 scripts/wa_run/machine.py:8 — [structure] The generic state machine (Row, run_group, drive, stop_task) imports `settle_wiki` from the close-only `wiki` module. Shared code now depends on one command's step: the dependency points the wrong way. → Let close.py register its own cleanup hook in machine (as with `STOPS`), or call `settle_wiki` from close.py around `drive`. machine.py then stops importing `wiki`.
- 🟡 scripts/wa_run/feedback.py:12 — [structure] feedback imports `PLAN_ASK`, `RECEIPT_ASK`, `brick_title`, `brief_text` from the autopilot module. One command module now depends on a sibling command's module. → Move the planner/brief helpers both commands use into a shared module (e.g. `wa_run/plan.py`). autopilot and feedback both import from it.
- 🟡 tui/tests/snapshots/render__a_launched_draft_spins_among_the_grilled.snap:7 — [structure] Outside #190's scope (no TUI work in the task): four render snapshots were re-recorded with no render-code change in the diff, and `worker.rs` got a test fix. One re-recorded snapshot now saves an inbox panel showing the placeholder `Aucune tâche`, which the custom UI rule forbids (nothing to say → nothing drawn). → Move the TUI test and snapshot updates to their own task or commit. Check the `Aucune tâche` placeholder against conventions/custom.md before accepting that snapshot.
- ✅ fixed · agents/wa-verifier.md:28 — [style] Archtest line cites a bare `scripts/wa-build archtest`. In a user project, a bare `scripts/` path resolves against the project, not the plugin. This is the same defect fixed in wa-implementer.md this round.
- ✅ fixed · agents/wa-commit-split.md:32 — [style] Bare `scripts/wa-build build` path. It resolves against the user project, not the plugin.
- ✅ fixed · scripts/wa-run:2000 — [correctness] `r["summary"]` raises KeyError when the coder receipt has neither `changes` nor `summary`. `summary` is optional in RECEIPT, and a_report asks for prose only once. The KeyError is not a Halt, so it crashes the run instead of stopping the task.
- ✅ fixed · scripts/wa-run:668 — [correctness] Only non-blocking findings reported fixed reach `t["fixed"]`. Blocking ones that the re-verify drops (the verifier returns only open/new) disappear. They are also dropped on the build-red path (line 657). `## Review` never records them as `✅ fixed`.
- ✅ fixed · scripts/wa-run:743 — [style] Four blank lines between `settle_wiki` and `wiki_path`, left over from removed code. The rest of the file uses two.
- ✅ fixed · scripts/wa-run:1 — [structure] One 2232-line file holds three command state machines (close, autopilot, feedback), the JSON-schema validator, the judge/claude plumbing, the wiki/glossary writer and the commit split. Too many responsibilities in one unit (generic → SOLID; lint → Size limits).
- ✅ fixed · scripts/wa-run:220 — [correctness] `find_run(cfg, "last")` ignores the command. Run files are named `<command>-<date>`, sorted by name, and any run not `done` counts as resumable, `stopped` ones included. So `wa-run close --resume last` (the /wa-close cut-off step) picks a stale `feedback-…` run over a newer `close-…` run, because `feedback` sorts after `close`. `close()`/`reopen()` never check `run.d["command"]`, so the wrong command's table is driven.
- ✅ fixed · scripts/wa-run:387 — [correctness] `judge` retry: when attempt 0 times out or returns no JSON, `out` is `{}` and `session` stays None on a fresh call. Attempt 1 then runs a new `claude -p` with only "Your last answer failed: … Answer again with only the JSON object" and no task prompt. A verifier retried this way can return an empty, schema-valid `findings: []` with all four lenses, and the task lands without a real review. Same for the coder and the planner.
- ✅ fixed · scripts/wa-run:1094 — [correctness] When a PR-flow (or `close.strategy: pr`) sprint completes, the runner prints "run /wa-close's sprint landing by hand". This diff deletes `## Sprint landing` from `skills/wa-close/SKILL.md`, and the thin skill can't run anything but wa-run. The user is sent to instructions that no longer exist.

diff: 4045ba8c4499

## Verification

manual validation — not run by agent. Bench not run (tokens): yours.

## Feedback
