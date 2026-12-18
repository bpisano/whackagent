# Scripts and hooks

Plugin scripts in `scripts/`, run by skills and by Claude Code hooks.

## Runner

`scripts/wa-run` drives `/wa-autopilot`, `/wa-feedback`, `/wa-close` (#190). Why: script holds flow, model only judges → far fewer tokens, nothing lands while red.

- Those 3 skills: run `wa-run`, relay output + questions. `/wa-code` stays skill (talks with user).
- Script writes every file but code, runs build + tests, commits, pushes. Models answer JSON only, validated against schema.
- Entry `scripts/wa-run`, code in `scripts/wa_run/`: one state table per command (`close.py`, `autopilot.py`, `feedback.py`), driver `machine.py`, model calls `calls.py`.
- State = guard + action. Next state picked by script, never by model output. Failed guard → task stops with reason, never skips.
- Plumbing called as is: `wa-flow`, `wa-round` (git + board jobs, `reference/round.md`), `wa-build`, `voice-check`, `wa-plan`.
- Backends `files`, `github`. Plane stops → #191.

### Flows

- close: take → review → autofix (≤ 3 rounds) → record → wiki → gate → land → publish → sprint. PR-flow sprint complete → PR not opened by runner, prints `wa-round sprint` command.
- autopilot: brief (planner) → waves → code → held runtime check → guard → report → deliver → publish. Wave ≤ 3 tasks with independent briefs; doubt → sequential. Stop after take → task blocked with question, batch goes on.
- feedback: take → triage → rules → fix → guard → report → deliver → publish. Triaged files ≤ `steps.feedback_plan_files` (2) → coder direct, else planner first. New behavior without file estimate → planner.
- Test branch round: notes sorted by owner task, one fix commit each, no task file or report.
- Guard: script reruns build + tests after coder, red → coder resumed ≤ 3 rounds. Receipt never trusted.
- Baseline: autopilot runs tests once on the base before any call. Red by name → those tests never block a task (`tests ⚠️ n already red on the base`), coder told. Red, no name readable → batch stops before any call.
- Output: line-buffered, `⏳` / `✓` / `✗` line per model call. Skills run it in background, never relay it: user follows in Claude Code's task list (relay via Monitor measured +45% cost, dropped). User lines in `discussion_language` (fr/en), models write receipt text in it.

### Model calls

- One lean `claude -p` per call: agent file + needed reference sections, no skills, user settings or MCP (runtime check server: `WA_RUN_MCP_CONFIG`).
- Invalid JSON → one retry, then task stops.
- Defaults: planner, verifier opus; coder, implementer, triage, wiki, commit-split, pr-writer sonnet. Override: config `models.<role>`, `models.effort*` (default medium); env `WA_RUN_MODELS`, `WA_RUN_EFFORT` win.
- Planner: `agents/wa-planner.md`, bricks with `detail` so coder writes without exploring.
- Findings on files no agent may edit (task file, reports, backlog, config) capped at 🟡, else landing blocked for good.

### Questions and resume

- Question → exit 3 + `WA-ASK: {…}`. Caller asks, reruns with `--resume <run> --answer`.
- Run file `<git-common-dir>/whackagent/runs/<run-id>.json`, saved after transitions and model calls. `--resume last` → newest run of same command, unfinished first.
- Halt after take → lock freed; card back to previous state when nothing pushed. Question keeps lock.
- Exit 0 done · 1 task stopped · 2 usage · 3 asks.

### Wiki and split

- Wiki agent (`agents/wa-wiki.md`) runs beside review, returns pages; script writes them. `compress_wiki: true` → pages asked compressed.
- Page red on `voice-check --ai` → one retry, then dropped with ⚠️. Path outside wiki dir refused.
- Glossary rows appended after last table row of file, known terms skipped.
- Commit split skipped on small diff (`steps.split_min_files`, `steps.split_min_lines`, one Changes line). Else model returns steps, script builds each on `wa-split/<key>`, final tree must equal head, else history kept.

### Worktrees and bench

- `wa-worktree-seed` also sets up git submodules, from main checkout copy when present.
- `scripts/bench <base sha> <branch sha> --fixture <name>`: two plugin versions on fixed project, hidden tests + blind quality score. Fixtures `todo`, `bookmarks`, `bookmarks-big` in `scripts/bench-fixtures/`. Spends subscription tokens.

## Session links

`scripts/session_links.py` writes `links.json` (git common dir): which session touched which task. Read by the TUI for threads and [[tui]] history.

- Row kinds: lock claim (phase, + `from`/`to` when the claim moved the card), `create`, state row `from → to`, `touch`.
- `scripts/board-hook` (PostToolUse) records them for every backend:
  - Edit or Write of a `{tasks}` file whose `status:` changed → state row `from → to`.
  - Same edit, status kept → one `touch` row per session and task (files `/wa-feedback` shows in history).
  - `git push`, `gh pr merge|close` → reconcile; moves it made linked, even when reconcile fails on one PR (error in `reconcile.log`).
- Board claim + its push reconcile cancel out: a feedback round shows no state change.
- `/clear` copies claims to the new session without their move.
- Old content unknown → nothing written.
