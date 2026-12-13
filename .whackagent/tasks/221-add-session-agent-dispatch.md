---
issue: 221
status: todo
wiki: [[scripts-and-hooks]]
note: "Measured experiment decided 2026-12-13. Mode claude -p stays until the bench says otherwise."
created: 2026-12-13
---

## Context / Decisions

> Mais justement on peut pas faire différement pour être plus claude friendly tout en restant déterministe ?

- Today `wa-run` calls each model itself (`judge()` → `claude -p`). The user's session sees nothing but the lines the script prints: no subagent, no live view.
- New mode, beside the current one: the session dispatches the agents, the script keeps the wheel.
  - `wa-run next <run>` → one JSON action: `agent` (id, role, subagent type, prompt, schema, task, parallel group), `ask` (WA-ASK as today), `done` (report).
  - Session runs every `agent` of the group at once (Agent tool, `whackagent:<agent>` with the role's model), writes each answer to a file, then `wa-run submit <run> <id> <file>`.
  - `submit` validates against the role's schema. Invalid → `next` returns the same agent with the error (one retry, as `judge()` today), then the task stops.
  - Script still owns every state, build, test, commit, push. Model output never picks the next state.
- Same state tables: `judge()` becomes the one switch between both modes (`claude -p` call, or an action returned to the session and the run saved until `submit`).
- Session context stays small: `next` and `submit` print one line each; prompts and answers live in files under the run folder, the Agent prompt points at the file.
- Mode chosen by config `runner.dispatch: process | session`, default `process` until the bench decides.
- Skills `/wa-autopilot`, `/wa-feedback`, `/wa-close`: `session` mode → loop `next` → Agent → `submit` (rules in `reference/runner.md`).
- Measure with `scripts/bench`: same fixture, both modes, compare cost, tokens, wall time, hidden test score. Keep the winner as default.

## Acceptance criteria

- `runner.dispatch: session` + `/wa-autopilot` on 2 independent tasks → 2 planner subagents then 2 coder subagents visible in the conversation, in parallel; tasks end to-test.
- An agent answer that breaks the schema → same agent asked again once with the error, then the task stops with the reason.
- `wa-run next` on a run waiting for a submit → returns the same pending actions (resume after a crash).
- `runner.dispatch: process` → behavior unchanged, `scripts/test-wa-run` green.
- `scripts/test-wa-run` covers session mode with a fake session (next/submit loop, no real claude).
- `scripts/bench` report with both modes side by side: cost, tokens, wall time, score.

## Implementation

## Review

## Verification

## Feedback
