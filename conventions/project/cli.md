# Project — CLI

> whackagent convention module · verifier: **conventions**. Trait `cli`: a command-line tool, run from a terminal.

## Rules

- **One parser.** Args parsed by the language's standard or chosen library, declared once. No hand-split `argv`, no flag read deep in the code.
- **Parse at the edge.** `main` parses args into a typed value, hands it to the logic. Logic never sees raw strings or flags.
- **Exit codes mean something.** `0` success, non-zero failure. Usage error ≠ runtime error (e.g. `2` vs `1`). Never exit `0` after a failure.
- **stdout = data, stderr = messages.** Results a script pipes go to stdout. Progress, warnings, errors go to stderr. Never mix.
- **Machine output stable.** Output meant to be parsed (`--json`, one item a line) keeps its shape; no color, no decoration in it.
- **No prompt when not a tty.** stdin not a terminal → never ask; take a flag (`--yes`, `--force`) or fail with a clear message.
- **No color when not a tty.** Honor `NO_COLOR`; plain text when stdout is piped.
- **`--help` on every command.** Lists args, flags, defaults. `-h` same. Help exits `0`.
- **Errors say what to do.** One line: what failed + next action. No stack trace unless `--verbose` / debug.
- **I/O injected.** Commands take args, stdout, stderr as parameters; logic never writes to the global streams.

## Review checklist (architecture category)

- Args parsed once, at `main`, into a typed value; no raw flag read in logic.
- Exit codes: non-zero on every failure path; usage and runtime errors distinct.
- Data on stdout, messages on stderr; machine output undecorated.
- No interactive prompt reachable when stdin is not a tty.
- No color when piped or `NO_COLOR` set.
- New command or flag listed in `--help`.
- Error messages name the next action; no raw trace by default.
- Logic writes only to injected streams.
