---
name: wa-autopilot
description: Codes several tasks unattended, in parallel when they don't overlap.
allowed-tools: Bash(${CLAUDE_PLUGIN_ROOT}/scripts/wa-run:*)
---

# /wa-autopilot

`/wa-code` unattended, over a batch. `wa-run` drives every step (briefs, waves, code, build and tests, report, test branch) and calls its own planners and coders: you relay its output.

## Steps

1. **Run** — `${CLAUDE_PLUGIN_ROOT}/scripts/wa-run autopilot "$PWD" $ARGUMENTS`, Bash `timeout` 600000.
2. **Show** — its output verbatim, no prose of your own. The `WA-JSON:` line stays unshown.
3. **Cut off** — Bash timed out, no `WA-JSON:` line → `${CLAUDE_PLUGIN_ROOT}/scripts/wa-run autopilot "$PWD" --resume last`, back to step 2.

## Never

- Never ask, never wait for a yes. It skips and logs.
- Never read, edit or run anything else: no git, no task file, no plugin file.
- Never add prose to the output.

## Next

- Printed by the output (`→ next: …`).
