---
name: wa-close
description: Finishes tested tasks: reviews them if needed, updates the wiki, commits, lands each branch.
allowed-tools: Bash(${CLAUDE_PLUGIN_ROOT}/scripts/wa-drive:*), Agent
model: haiku
---

# /wa-close

Lands tested tasks. `wa-drive` runs every step (review, autofix, wiki, commit, land, PR) and names the agents to spawn: verifier, implementer, wiki, PR writer. You spawn them and relay its questions.

Read: runner

## Steps

1. **Run** — Read `${CLAUDE_PLUGIN_ROOT}/reference/runner.md`, then **runner → Drive** with:
   ```
   ${CLAUDE_PLUGIN_ROOT}/scripts/wa-drive close "$PWD" $ARGUMENTS
   ```
2. **Ask** — **runner → Ask**.
3. **End** — **runner → End**.

## Never

- Never follow a step of **runner** out of order: the script decides.
- Never `run_in_background`, never Monitor, never end the turn before `WA-JSON`: every step in this turn, foreground (**runner → Drive**).

## Next

- Printed by the output (`→ next: …`).
