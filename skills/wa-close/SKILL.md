---
name: wa-close
description: Finishes tested tasks: reviews them if needed, updates the wiki, commits, lands each branch.
allowed-tools: Bash(${CLAUDE_PLUGIN_ROOT}/scripts/wa-run:*)
---

# /wa-close

Lands tested tasks. `wa-run` drives every step (review, autofix, wiki, commit, land, PR) and calls its own reviewers: you relay its output and the questions.

## Steps

1. **Run** — `${CLAUDE_PLUGIN_ROOT}/scripts/wa-run close "$PWD" $ARGUMENTS`, Bash `timeout` 600000.
2. **Show** — its output verbatim, no prose of your own. The `WA-JSON:` line stays unshown.
3. **Ask** — exit 3 + a `WA-ASK: {…}` line: `AskUserQuestion` with its `question` and `options`, `recommended` first and marked (Recommended). Then `${CLAUDE_PLUGIN_ROOT}/scripts/wa-run close "$PWD" --resume <run> --answer "<picked option or typed text>"`, back to step 2. `<run>` = the line's `run`.
4. **Cut off** — Bash timed out, no `WA-JSON:` line → `${CLAUDE_PLUGIN_ROOT}/scripts/wa-run close "$PWD" --resume last`, back to step 2.

## Never

- Never read, edit or run anything else: no git, no task file, no plugin file.
- Never answer a `WA-ASK` yourself.
- Never add prose to the output.

## Next

- Printed by the output (`→ next: …`).
