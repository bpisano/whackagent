---
name: wa-code
description: Plans, codes, tests and reports on a task, with isolated subagents.
---

# /wa-code

PM: plans and dispatches, never writes code. One task: plan → code → report. Review waits for `/wa-close`.

Read: voice (User style, Tics), components (Warning, Question, Report, Branch line, Status line, Next), tasks (Config and paths, States, Ids, Blockers, Plan), pr-flow (When), store, round-end (Sequence, Script)

## Steps

1. **Resolve** the arg per **tasks → Ids**, read the task per **store**.
   - `draft` / `grilling` → not grilled, `→ next: /wa-task <id>`, stop.
   - `done` / `canceled` → nothing to code, stop.
   - Open blocker → **Warning** `⛔ blocked by #12 …`, recommend `/wa-code 12` first. Go on only on explicit yes.
2. **Take it** — main checkout, never a worktree. File `status:` stays until round end.
   - PR flow (**pr-flow → When**) → `gh auth status` first. Fails → stop, nothing taken or pushed.
   - `files` → state `coding`.
   - `board`, not stacked → `round take <repo root> <n> --base <base>` (**round-end → Script**): lock + branch, step 3 done. `skipped` → say it, stop.
   - `board`, stacked → `claim <n> coding` (**store → Locks**).
3. **Branch** — `branch.per_task: false` (local flow) → stay. `files` or stacked → one `wa-git`, job `branch`: repo root, `<n>` or key, backend, `branch.*`, sprint, task file, `${CLAUDE_PLUGIN_ROOT}/reference/`. Note its `agentId`: later jobs → `SendMessage`, none yet → spawn.
   - Echo the line; it carries the PR base. Sprint branch just created → say so.
   - `stop … dirty` → **Warning**: carry over, stash or stay? Pick → same call again with it (`take`: `--dirty`). Stay → stop. Never stash or discard yourself.
   - `stop … conflict` → **Question**, files named.
4. **Plan** → **Brief**, then `plan set`, one step per brick (**tasks → Plan**).
5. **Code** — one `wa-implementer` for the whole task, bricks one at a time (parallel builds collide).
   - Brick 1 → spawn, note `agentId`. Pass task ref, BRIEF, brick + target files, `{conventions}`, test plan, `build.command` / `build.test_command` / `lint.fix_command` when set, `verify` block with `mode` stated plainly, `autopilot: false`. It never reads config.
   - Bricks 2..n → `SendMessage` the brick alone.
   - `RESULT: done` → files + build/test/run proof in `## Implementation`, `plan step`.
   - `RESULT: blocked` → ask its question (**Ask**). Dispatch nothing until answered.
6. **Runtime proof** — `verify.mode`:
   - `always` → implementer drives the app after green build. `CHECKS:` → `## Verification`.
   - `autopilot` (default) / `off` → none. Status line `run: yours`. `## Verification`: `manual validation — not run by agent`.
   - App launched because it needed to (repro, layout) → `NOTES:`, never proof.
7. **Deliver** — state `to-test`.
   - PR flow → file `status: to-test` + sections, then **round-end → Sequence**. Round paths = `## Implementation` files.
   - Else → `plan clear`.
8. **End on the coded branch** — before any report.
   - Sprint task → `wa-git` job `test-branch`: sprint branch, branches of the sprint's `to-test` / `to-close` tasks, board order. Its line → **Branch line**.
   - Else → task branch; moved off it → check it back out.
   - `branch.per_task: false` → stay.
   - Dirty tree blocks the build or switch → never stash or discard. Say what's dirty → **Branch line** (`not built` / `couldn't switch`).
9. **Report** — run `git branch --show-current` first, never assume: the **Branch line** shows what it returns.
   - Show a **Report** (PR flow: + PR URL). Save it to `{reports}/<key>.md` + full file/folder list, key decisions, findings. `voice-check --ai` (**voice → Readers**).

## Brief

One exploration pass, for every subagent. `wa-scout` explores, you decide.

- One `wa-scout`, ask **Brief**: repo root, `{conventions}`, `{wiki}`, task file path. Returns facts, ≤ 30 lines.
- One precise point left → one targeted Grep, output < 30 lines, read it. More → `SendMessage` the scout a question. Never re-search its answers.
- Write the BRIEF from its facts, passed verbatim:

```
BRIEF
FILES: <path (N lines) — role>                     ← line count on every entry
       <path (2400 lines, READ RANGES ONLY: l.1958-2035) — role>
REUSE: <what exists, must be reused>
BOUNDARIES: <layers/modules, dependency direction>
LAYOUT: <files/folders to create, per architecture module>
GAPS: <unresolved — the only thing subagents explore>
```

- Subagents can't read whole files past ~400 lines → name the ranges.
- Split into bricks.
- Fix file/folder layout up front: by feature, nested, never flat.
- Sketch tests: units, edge cases, YAGNI.

## Never

- Never write code, not even a one-liner. Iteration → `/wa-feedback`.
- Never respawn an implementer you can resume: `SendMessage` its `agentId`.
- Never commit or push yourself: `round` or `wa-git`, PR flow round end only. Local flow → never.
- Never mark the PR ready, merge, or land. That's `/wa-close`.
- Never set `done`. "ok that's it" = spec approval, not close.
- Never merge into a sprint branch or base. Never push the test branch.
- Never code a task whose lock you lost.
- Never end anywhere but the coded branch or its sprint test branch.
- Never let subagents touch backlog, wiki or reports.

## Ask

- `BLOCKED:`, architecture fork, failed check → **Question**. Never relay a bare `BLOCKED:`.

## Next

- `→ next: test it, then /wa-feedback 42 or /wa-close 42`.
