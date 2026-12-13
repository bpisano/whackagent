---
name: wa-feedback
description: Applies your notes on a coded task, then re-checks it. Use after /wa-code or /wa-autopilot.
allowed-tools: Bash(${CLAUDE_PLUGIN_ROOT}/scripts/wa-run:*), Monitor, TaskStop, Agent, SendMessage, Write
---

# /wa-feedback

Applies the user's notes on a coded task, without losing rules. Ends at `to-test`. `wa-run` triages the notes, fixes, proves build and tests, writes the task file and report: you relay its output and its questions.

Read: runner

## Steps

1. **Run** — **runner → Run** with:
   ```
   ${CLAUDE_PLUGIN_ROOT}/scripts/wa-run feedback "$PWD" --stdin <<'WA_NOTES'
   $ARGUMENTS
   WA_NOTES
   ```
   Notes reach the script through stdin, never through a shell string.
2. **Ask** — **runner → Ask**.
3. **Agents** — exit 4: **runner → Agents**.
4. **Cut off** — **runner → Cut off**.

## Never

- Never skip **runner → Run**: no blocking Bash call, the user follows live.

## Next

- Printed by the output (`→ next: …`).
