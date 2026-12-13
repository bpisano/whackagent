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
3. **End** — run's completion notice → TaskStop the Monitor. Read the output file, show it as it is, minus `⏳ ✓ ✗` lines, `WA-AGENT:` lines and the `WA-JSON:` line.

## Ask

Exit 3 + a `WA-ASK: {…}` line → `AskUserQuestion` with its `question` and `options`, `recommended` first and marked (Recommended). Then **Run** again with `<cmd> --resume <run> --answer "<picked option or typed text>"`, `<run>` = the line's `run`.

## Agents

Exit 4 + `WA-AGENT: {…}` lines (config `runner.dispatch: session`): the script waits for agents you run. Fields: `id`, `role`, `task`, `agent`, `model`, `resume`, `prompt_file`, `answer_file`.

1. In ONE message, one call per line, all at once:
   - `resume` null → `Agent`: `subagent_type` = `agent`, `model` = `model`, description `<task> <role>` (no task → `<role>`), prompt `Read <prompt_file> and do it. Your final message is only the JSON object it asks for.`
   - `resume` set → `SendMessage` to `resume`, same message.
2. Each agent's final message → `Write` to its `answer_file`, verbatim. Keep each `agentId`.
3. **Run** again: `<cmd> --resume <run> --submit <id> <answer_file> <agentId>`, one `--submit` per line.
4. Exit 4 again → repeat. A bad answer comes back as a new line for the same `id`, `resume` set: same steps.

## Cut off

Run ended with no `WA-JSON:` line → **Run** again with `<command> "$PWD" --resume last`.

## Never

- Never read, edit or run anything else (but **Agents**): no git, no task file, no plugin file.
- Never answer a `WA-ASK` yourself.
- Never read a `prompt_file`, never edit or write an answer yourself.
- Never add prose to the output.
