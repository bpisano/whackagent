---
name: wa-autopilot
description: Codes several tasks unattended, in parallel when they don't overlap.
allowed-tools: Bash(${CLAUDE_PLUGIN_ROOT}/scripts/wa-drive:*), Agent
model: haiku
---

# /wa-autopilot

`/wa-code` unattended, over a batch. `wa-drive` runs every step (batch, waves, build and tests, report, test branch) and names the agents to spawn: planners, coders. You spawn them.

Read: runner

## Steps

1. **Run** — Read `${CLAUDE_PLUGIN_ROOT}/reference/runner.md`, then **runner → Drive** with:
   ```
   ${CLAUDE_PLUGIN_ROOT}/scripts/wa-drive autopilot "$PWD" $ARGUMENTS
   ```
2. **End** — **runner → End**.

## Never

- Never ask, never wait for a yes. It skips and logs.
- Never follow a step of **runner** out of order: the script decides.
- Never `run_in_background`, never Monitor, never end the turn before `WA-JSON`: every step in this turn, foreground (**runner → Drive**).

## Next

- Printed by the output (`→ next: …`).
