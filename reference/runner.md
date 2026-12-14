# Runner

How a skill drives `scripts/wa-drive`. The script runs every step and checks every answer; the session only spawns the agents it names. `<cmd>` = the skill's `wa-drive` line.

## Drive

Every step in this one turn: the skill's model holds only for it.

1. **Run** — Bash `<cmd>`, foreground, `timeout` 600000.
2. **Route** — on the output's last `WA-` line:
   - `WA-NEXT: {…}` → **Spawn**, then **Run** its `then` as it is, back to 2.
   - `WA-ASK: {…}` → **Ask**.
   - `WA-JSON: {…}` → **End**.
   - none (cut off, crash) → **Run** `${CLAUDE_PLUGIN_ROOT}/scripts/wa-drive resume "$PWD" last`, back to 2.

## Spawn

- Each entry of `agents` → one Agent call, every field copied as it is: `run_in_background: false` too, never left out (default = async).
- All the entries in ONE message: they run side by side and return in this turn.
- Their replies: never read, never relayed. The script reads what they sent.

## Ask

`AskUserQuestion` with its `question` and `options`, `recommended` first and marked (Recommended). Then **Run** `${CLAUDE_PLUGIN_ROOT}/scripts/wa-drive resume "$PWD" <run> --answer "<picked option or typed text>"`, `<run>` = the line's `run`, back to **Drive** 2.

## End

Show the last output as it is, minus the `⏳` lines and the `WA-` line. Nothing else.

## Never

- Never `run_in_background` (Bash or Agent), never Monitor, never end the turn to wait: a wake-up runs on the default model.
- Never read code, diffs, task files or the agents' prompt files: the agents do.
- Never edit a file, never run git or another script.
- Never write an agent's answer, never answer a `WA-ASK` yourself.
- Never stop while the last output ends in `WA-NEXT`: the Stop hook sends you back.
