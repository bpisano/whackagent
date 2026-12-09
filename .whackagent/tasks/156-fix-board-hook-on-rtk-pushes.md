---
issue: 156
status: to-close
wiki: [[scripts-and-hooks]]
note: Found while testing the Inbox sprint (2026-12-09): Courriel autopilot tasks stayed in coding after their push.
created: 2026-12-09
---

## Context / Decisions

- RTK's PreToolUse hook rewrites `git push …` into `rtk git push …`. The PostToolUse event carries the rewritten command.
- `scripts/board-hook` matches pushes with `(^|[;&|(]\s*)git\s+push\b`: `rtk ` before `git` fails it, so no reconcile runs after the push. The card stays `coding`, the lock stays, the TUI shows `‖`.
- Fix: accept an optional `rtk ` (and `rtk proxy `) prefix before `git push`. `gh pr merge|close` already match (`\b`).
- Same parse: `pushed_branches` reads `2>&1` as a branch. Harmless (reconcile drops it), cut it anyway: drop words with a redirection.
- Out of scope: `git -C <dir> push`.

## Acceptance criteria

- After `cd <worktree> && rtk git push origin wa/42-x`, the hook reconciles #42: the card follows the task file's `status:` and the lock is released.
- `rtk git push origin HEAD:wa/42-x 2>&1 | tail -3` targets `wa/42-x` only.
- `scripts/test-board-hook` covers both and stays green.

## Implementation

- `scripts/board-hook`: `PUSH` accepts `rtk ` / `rtk proxy ` before `git push`; `pushed_branches` skips words with `<` or `>`, and the word after a bare operator (`REDIRECT`: `>`, `2>`, `&>`, `>>`, `<`).
- `scripts/test-board-hook`: six commands (rtk, rtk proxy, `2>&1 | tail`, `>/dev/null`, `> /dev/null`, `2> err.log`) each target `wa/42-x` only. Green.

## Review

Round `validation` · 2026-12-09 · base origin/main · on 21e5122 + autofix
- 🟡 scripts/board-hook — [correctness] spaced redirect target (`> /dev/null`) read as branch → fixed
- 🟡 scripts/board-hook — [style] 185-char `specs` comprehension → `REDIRECT` regex, split → fixed
- 🟡 task file — [correctness] `## Implementation` stale → fixed
- LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓ · ✅ review clean

## Verification

## Feedback
