---
name: wa-autopilot
description: Codes several tasks unattended, in parallel when they don't overlap.
allowed-tools: Bash(${CLAUDE_PLUGIN_ROOT}/scripts/wa-run:*), Monitor, TaskStop, Agent, SendMessage, Write
---

# /wa-autopilot

`/wa-code` unattended, over a batch. `wa-run` drives every step (briefs, waves, code, build and tests, report, test branch) and calls its own planners and coders: you relay its output.

Read: runner

## Steps

1. **Run** — **runner → Run** with:
   ```
   ${CLAUDE_PLUGIN_ROOT}/scripts/wa-run autopilot "$PWD" $ARGUMENTS
   ```
2. **Agents** — exit 4: **runner → Agents**.
3. **Cut off** — **runner → Cut off**.

## Never

- Never ask, never wait for a yes. It skips and logs.
- Never skip **runner → Run**: no blocking Bash call, the user follows live.

## Next

- Printed by the output (`→ next: …`).
