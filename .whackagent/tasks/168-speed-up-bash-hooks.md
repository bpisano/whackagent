---
issue: 168
status: to-test
wiki:
note: pr-guard and board-hook post-tool start Python on every Bash call.
created: 2026-12-10
---

## Context / Decisions

- `hooks.json` `matcher: Bash` runs both Python hooks on every Bash call: two interpreters per command, even for `ls`.
- Shell wrapper reads the hook input, `grep -qE 'git push|gh pr|-board'`, starts Python only on a match. Loose filter: Python keeps its exact regexes, same behavior.
- Not the `if` field of `hooks.json`: depends on the Claude Code version.
- Also fix: `pr-guard` denies a heredoc whose text quotes the PR create command (seen while writing these tasks). Match the command, not the text it writes.

## Acceptance criteria

- `ls` → no Python process started by the hooks.
- `git push` on a task branch → card reconciled as today.
- PR create with a bad body → still denied with the ❌ lines.
- `cat <<EOF > notes.md` whose text quotes the PR create command → allowed.
- `github-board claim` / `release` → session link still recorded.
- `scripts/test-board-hook` green.

## Implementation

- New `scripts/bash-hook <hook> [args…]`: reads stdin in plain bash, regex `git push|gh pr|-board`, match → `exec` sibling hook with same stdin + args, else `exit 0`. bash 3.2 ok.
- `hooks/hooks.json`: both Bash entries go through `bash-hook` (`pr-guard`, `board-hook post-tool`). Other events unchanged.
- `scripts/pr-guard`: PR create/edit matched at command position only (optional `rtk (proxy)` prefix), on `code_only(command)` = quoted text + heredoc bodies blanked. `$(…)` in double quotes kept as code.
- Tests: `test-board-hook` posts through `bash-hook`; `test-pr-check` new cases (rtk prefix and quoted command substitution denied; heredoc + commit text allowed; real create after heredoc denied); new `test-bash-hook` with fake `python3` logging calls.
- Pre-existing, not fixed: `gh_args` misreads the body file when the create sits inside `$(…)` with `-F`.

## Review

## Verification

- `scripts/test-bash-hook` ✅ (`ls`, `cargo test`, `git status` → no Python)
- `scripts/test-pr-check` ✅ · `scripts/test-board-hook` ✅ · `scripts/test-wa-clean` ✅
- build ✅ (lint-skills + clippy + release)
- `cargo test`: 823 ✅, 1 ❌ pre-existing (`sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`), no tui change; same failure on #165 without its diff.

## Feedback
