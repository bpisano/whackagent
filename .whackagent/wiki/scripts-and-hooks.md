# Scripts and hooks

Plugin scripts in `scripts/`, run by skills and by Claude Code hooks.

## Session links

`scripts/session_links.py` writes `links.json` (git common dir): which session touched which task. Read by the TUI for threads and [[tui]] history.

- Row kinds: lock claim (phase, + `from`/`to` when the claim moved the card), `create`, state row `from → to`, `touch`.
- `scripts/board-hook` (PostToolUse) records them for every backend:
  - Edit or Write of a `{tasks}` file whose `status:` changed → state row `from → to`.
  - Same edit, status kept → one `touch` row per session and task (files `/wa-feedback` shows in history).
  - `git push`, `gh pr merge|close` → reconcile; moves it made linked, even when reconcile fails on one PR (error in `reconcile.log`).
- Board claim + its push reconcile cancel out: a feedback round shows no state change.
- `/clear` copies claims to the new session without their move.
- Old content unknown → nothing written.
