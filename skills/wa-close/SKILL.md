---
name: wa-close
description: Finishes tested tasks: reviews them if needed, updates the wiki, commits, lands each branch.
allowed-tools: Bash(${CLAUDE_PLUGIN_ROOT}/scripts/wa-run:*), Monitor, TaskStop, Agent, SendMessage, Write
---

# /wa-close

Lands tested tasks. `wa-run` drives every step (review, autofix, wiki, commit, land, PR) and calls its own reviewers: you relay its output and the questions.

Read: runner

## Steps

1. **Run** — **runner → Run** with:
   ```
   ${CLAUDE_PLUGIN_ROOT}/scripts/wa-run close "$PWD" $ARGUMENTS
   ```
2. **Ask** — **runner → Ask**.
3. **Agents** — exit 4: **runner → Agents**.
4. **Cut off** — **runner → Cut off**.

## Never

- Never skip **runner → Run**: no blocking Bash call, the user follows live.

## Next

- Printed by the output (`→ next: …`).
