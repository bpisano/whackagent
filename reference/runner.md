# Runner

How a skill drives `scripts/wa-run`. `<cmd>` = the skill's `wa-run` line.

## Run

1. **Start** — Bash, `run_in_background: true`: `<cmd>`. No timeout, never a blocking call. Its output streams line by line in the user's task list (`⏳` / `✓` a model call): never relay it.
2. **End** — run's completion notice → read its output file, show it as it is, minus `⏳ ✓ ✗` lines and the `WA-JSON:` line.

## Ask

Exit 3 + a `WA-ASK: {…}` line → `AskUserQuestion` with its `question` and `options`, `recommended` first and marked (Recommended). Then **Run** again with `<cmd> --resume <run> --answer "<picked option or typed text>"`, `<run>` = the line's `run`.

## Cut off

Run ended with no `WA-JSON:` line → **Run** again with `<command> "$PWD" --resume last`.

## Never

- Never read, edit or run anything else: no git, no task file, no plugin file.
- Never answer a `WA-ASK` yourself.
- Never add prose to the output.
