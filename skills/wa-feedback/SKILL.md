---
name: wa-feedback
description: Applies your notes on a coded task, then re-checks it. Use after /wa-code or /wa-autopilot.
allowed-tools: Bash(${CLAUDE_PLUGIN_ROOT}/scripts/wa-run:*)
---

# /wa-feedback

Applies the user's notes on a coded task, without losing rules. Ends at `to-test`. `wa-run` triages the notes, fixes, proves build and tests, writes the task file and report: you relay its output and its questions.

## Steps

1. **Run** — the notes reach the script through stdin, never through a shell string. Bash `timeout` 600000:
   ```
   ${CLAUDE_PLUGIN_ROOT}/scripts/wa-run feedback "$PWD" --stdin <<'WA_NOTES'
   $ARGUMENTS
   WA_NOTES
   ```
2. **Show** — its output verbatim, no prose of your own. The `WA-JSON:` line stays unshown.
3. **Ask** — exit 3 + a `WA-ASK: {…}` line: `AskUserQuestion` with its `question` and `options`, `recommended` first and marked (Recommended). Then `${CLAUDE_PLUGIN_ROOT}/scripts/wa-run feedback "$PWD" --resume <run> --answer "<picked option or typed text>"`, back to step 2. `<run>` = the line's `run`.
4. **Cut off** — Bash timed out, no `WA-JSON:` line → `${CLAUDE_PLUGIN_ROOT}/scripts/wa-run feedback "$PWD" --resume last`, back to step 2.

## Never

- Never read, edit or run anything else: no git, no task file, no plugin file.
- Never answer a `WA-ASK` yourself.
- Never add prose to the output.

## Next

- Printed by the output (`→ next: …`).
