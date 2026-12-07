---
issue: 85
status: to-close
wiki: [[tui]], [[scripts-and-hooks]]
note: Seen on #75. wa-close took the review locks in a loop (`for n in …; github-board claim $n coding --keep-state`). The hook links only literal numbers, so no session link. The row spun with no agent, and Enter would open a new conversation.
created: 2026-12-07
---

## Context / Decisions

- A row spins only while a session is working on the task. A lock held here with nobody working must not look like work in progress.
- **Link written by the board scripts.** `github-board` and `plane-board` `claim` / `release` write the session link to `~/.cache/whackagent/links.json` themselves, with the session id from `CLAUDE_CODE_SESSION_ID`. That covers every command shape: loop, `$n`, output sent to `/dev/null`. `board-hook` stops writing claim rows. It only adds the `agent_id` of autopilot workers to the row the script wrote, never a second row.
- No `CLAUDE_CODE_SESSION_ID` (a claim made in a plain terminal) → no link, same as today.
- **Badge on a row with a lock held here**, the same symbols as the sessions panel:
  - session working → spinner
  - session asked a question → `?`
  - session stopped on a blocker → `✗`
  - session gone, or its turn ended with nothing asked → `‖`
- **Question detection**: a session asks a question when any line of its last text ends with `?` (bold `**` and spaces ignored). Today only a text ending with `?` counts, so whackagent's Question shape (`?` on line 1, then `→ …` and `Alt: …`) reads as idle. Fixes the sessions panel too.
- A session running in the main checkout proves nothing: the user runs other sessions there. Without a link, only a session in the worktree the claim names counts as the holder.
- **Enter on a held task**: attach the linked session if it is live, resume it if it ended. Never a new conversation.
- **No session known** (no link, nothing in the claimed worktree) → Enter opens nothing. The footer says so and gives the way out: `/wa-task release <n>`.
- Out of scope: searching Claude transcripts for old claims, so locks taken before this fix (like #75) stay unlinked.
- A draft exists uncommitted in the main checkout (`wa/autopilot-2026-12-07-test`): `tui/src/domain/session_target.rs` (spinner only while the linked session runs) and a "literal number" rule in `reference/store-github.md`. Reuse the TUI part. Drop the rule, the board scripts make it unneeded.

## Acceptance criteria

- `claim 75 coding --keep-state` run in a loop (`for n in 75; do … claim $n …`) → `links.json` has a row for #75 with the session id of the calling session.
- Same claim from a Claude subagent → one row only, with its `agent_id`.
- `claim` run outside Claude (no `CLAUDE_CODE_SESSION_ID`) → no row, claim still works.
- Lock held here, its session working → row spins.
- Lock held here, its session waiting on a question → row shows `?`.
- Session whose last text is a Question (`**Which gesture?**`, then `→ …`, then `Alt: …`) → `?` on its row and in the sessions panel.
- Session whose last text ends with `ok?` → `?`.
- Lock held here, its session blocked → row shows `✗`.
- Lock held here, its session gone or idle → row shows `‖`.
- Lock held here with no link, another session running in the main checkout → row shows `‖`, not the spinner.
- Enter on a `?`, `✗` or idle `‖` row → attaches the session that holds the lock.
- Enter on a `‖` row whose session ended → resumes that session.
- Enter on a held row with no session known → no new conversation, notice shows `/wa-task release <n>` (top bar, where notices live).

## Implementation

- Board scripts write the session link: new `scripts/session_links.py` (shared: `links_path`, `main_checkout`, `edit_links`, `record`). `github-board` / `plane-board` call `record` in `main()` after a successful `claim` / `release`, session from `CLAUDE_CODE_SESSION_ID`. No env → no row. Taken / wrong state / error → `Failure` first, no row. Link write failure → stderr note only.
- `board-hook`: no more claim/release rows. `tag_agent` sets `agent_id` on rows of that session (project + event match, ≤ 300 s, tasks printed in output when any). Never adds a row. /clear unchanged.
- TUI `session_target.rs`: marks `Working` (session Running) · `Asking` (`?`) · `Blocked` (`✗`) · `Interrupted` (`‖`, ended / idle / unknown). Session via link (top-level, worker → parent), else session in claimed worktree, never main checkout. New `SessionTarget::Unknown`: lock held here, no link, nothing in claimed worktree.
- `app.rs`: Enter on `Unknown` opens nothing, notice `Aucune session connue · /wa-task release <n>` (top bar, where notices live).
- `transcript.rs`: question = any line of last text ending with `?` (trailing `*`, `_`, spaces stripped) or AskUserQuestion.
- Tests: `scripts/test-board-hook` rewritten (loop `$n`, subagent, no env, taken, release, workers side by side, /clear). `scripts/test-github-board` link checks. Rust tests per mark, Enter target, question shape.
- Known limit: autopilot workers share the parent session id; two workers, same project, output to `/dev/null` within 300 s may swap `agent_id`.
- Older link of the task (earlier round) + current lock unlinked → Enter resumes that older session.
- Build ✅ (`lint-skills`, clippy `-D warnings`, release build). Tests ✅ 588 + 12 + 1; `a_delivery_pushed_while_closed_shows_from_its_branch` flaky in full runs, pre-existing. `test-board-hook` ✅, `test-github-board` ✅.

## Review

Round `validation` (2026-12-07) · lenses style ✓ elegance ✓ structure ✓ correctness ✓ · autofix 2 rounds → clean.
- 🟠 Enter target vs badge read different sessions (dead link + other session in claimed worktree) → fixed, worktree only without link
- 🟡 running holder lost to newer ended link on Enter → fixed, hold link first
- 🟡 `board-hook` failed claim tagged every recent row → fixed, `failed(event)` guard back
- 🟡 `?` inside code fences read as question → fixed, fences skipped
- 🟡 double `app.target()` → one match · duplicate `git` in `board-hook` → `session_links.git` · `Hold::Here` doc · `session_links.git` docstring → fixed
- 🟡 AC said footer, notice in top bar → accepted at manual validation, AC aligned

## Verification

manual validation — not run by agent

## Feedback
