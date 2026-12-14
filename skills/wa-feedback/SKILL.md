---
name: wa-feedback
description: Applies your notes on a coded task, then re-checks it. Use after /wa-code or /wa-autopilot.
allowed-tools: Bash(${CLAUDE_PLUGIN_ROOT}/scripts/wa-drive:*), Agent
model: haiku
---

# /wa-feedback

Applies the user's notes on a coded task, without losing rules. Ends at `to-test`. `wa-drive` triages, fixes, proves build and tests, writes the task file and report through the agents it names; you spawn them and relay its questions.

Read: runner

## Steps

1. **Run** — Read `${CLAUDE_PLUGIN_ROOT}/reference/runner.md`, then **runner → Drive** with:
   ```
   ${CLAUDE_PLUGIN_ROOT}/scripts/wa-drive feedback "$PWD" --stdin <<'WA_NOTES'
   $ARGUMENTS
   WA_NOTES
   ```
   Notes reach the script through stdin, never through a shell string.
2. **Ask** — **runner → Ask**.
3. **End** — **runner → End**.

## Never

- Never follow a step of **runner** out of order: the script decides.
- Never `run_in_background`, never Monitor, never end the turn before `WA-JSON`: every step in this turn, foreground (**runner → Drive**).

## Next

- Printed by the output (`→ next: …`).
