# Runner

How a skill drives `scripts/wa-run`. `<cmd>` = the skill's `wa-run` line. The user sees progress live, never a silent wait.

## Run

1. **Start** — Bash, `run_in_background: true`: `<cmd>`. Keep the output file path it returns.
2. **Follow** — Monitor, `timeout_ms` 1800000, description `wa-run <command>`:
   ```
   tail -n +1 -F <output file> | grep --line-buffered -E '^(⏳|✓|✗) '
   ```
   - Each event → its lines as they are, nothing added.
   - Expired, run still going → same Monitor, `tail -n 0 -F`.
3. **End** — run's completion notice → TaskStop the Monitor. Read the output file, show it as it is, minus `⏳ ✓ ✗` lines and the `WA-JSON:` line.

## Ask

Exit 3 + a `WA-ASK: {…}` line → `AskUserQuestion` with its `question` and `options`, `recommended` first and marked (Recommended). Then **Run** again with `<cmd> --resume <run> --answer "<picked option or typed text>"`, `<run>` = the line's `run`.

## Cut off

Run ended with no `WA-JSON:` line → **Run** again with `<command> "$PWD" --resume last`.

## Never

- Never read, edit or run anything else: no git, no task file, no plugin file.
- Never answer a `WA-ASK` yourself.
- Never add prose to the output.
