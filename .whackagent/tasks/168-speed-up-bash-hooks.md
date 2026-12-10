---
issue: 168
status: todo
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

## Review

## Verification

## Feedback
