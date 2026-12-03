---
issue: 14
status: to-close
wiki: [[tui]], [[scripts-and-hooks]], [[skills]]
note: Grilled 2026-12-02 with the TUI rewrite + conventions split.
created: 2026-12-02
---

## Context / Decisions

proto: [[protos/tui]] · https://claude.ai/artifact/7SyqsVVkDL2t5SmdREPb8G (validated v7)

- Task (file + branch) = the only shared truth. Conversations are a local index per machine: a session id is useless on another machine.
- `board-hook` writes the link, never the model: on each `claim` / `release` it records `session_id` (+ `agent_id` for autopilot workers; check it reaches hook input) → `~/.cache/whackagent/links.json`: task → list of sessions (phase, date).
- Liveness from the session pid (`~/.claude/sessions`), not from `SessionEnd` (missing on kill, reboot, power loss).
- ↵ resolution:
  - live session here → focus tab or `claude attach`
  - ended here → `claude --resume <id>`
  - autopilot → parent conversation; row shows its worker state
  - nothing here (someone else had it, history purged) → new conversation with the command of the task state (`/wa-code #n`, `/wa-feedback #n`…)
  - several sessions → latest; one key lists the local history
- Display-only states: `‖` interrupted (pid dead, lock held), `⊗` held by someone else or orphan (owner + age, release → #29), `↑` unpushed work in the worktree.
- Lock never auto-released; task `status` never changed by an exit.
- Edge cases covered: `/exit`, terminal closed, iTerm quit, reboot, `/clear` (new session id), autopilot killed mid-wave, TUI killed (recomputes all at launch).
- Ends the TUI sprint: delete `tui-legacy/`.

## Acceptance criteria

- One scenario per edge case above, each with the expected icon and ↵ outcome, passes.
- Take over a task coded by another person: ↵ starts `/wa-code #n` here; the history then lists the new session.
- Kill an autopilot mid-wave: undelivered tasks show `‖`; ↵ resumes the parent.
- No code path infers a task from subagent description text.

## Implementation

stacked on: wa/12-add-agents-panel @ b8dcfde

- `board-hook`: each `github-board|plane-board claim|release <n> <phase>` records `{project, task, session_id, agent_id, phase, event, cwd, at}` in `~/.cache/whackagent/links.json` (`$WA_LINKS_FILE` in tests), file lock + tmp/rename, last 500 rows, `"taken": true` skipped. Hook input carries `agent_id` inside a subagent (session_id = parent). `/clear`: `SessionEnd clear` → `clear-end`, `SessionStart clear` → `clear-start`, new id takes over held tasks. `scripts/test-board-hook` (8 checks).
- TUI: `sources/links.rs`, claims parsed into `Lock` (`list --owners`), `git::unpushed`. `domain/session_target.rs` `resolve`: held by someone else → `⊗` (orphan > 24h), ↵ = new session with the state's command (`/wa-task`, `/wa-code`, `/wa-feedback`, `/wa-close`); else latest link: focus iTerm tab (interactive), `claude attach <8 chars>` (background), `claude --resume <id>` (ended). Interrupted `‖` = held here, session dead. Unpushed `↑` = worktree ahead or dirty.
- `actions/` (open_session, iterm AppleScript). History overlay (`screens/history.rs`), `Msg::ShowHistory` → bind `o` once #11 merges; `Msg::Open(TaskKey)` replaces #11's stub.
- Lock never released, status never changed by the TUI. No task inferred from agent description (grep test in both suites).
- Not done: worker state on the row (links carry `agent`), `files` backend has no claims → no links, `tui-legacy/` not deleted (main checkout, user), README + CLAUDE.md Release (`test-board-hook`) at release.
- Proof: clippy clean, build ✅, 208 + 6 tests (one per edge case: /exit, terminal closed, iTerm quit, reboot, /clear, autopilot killed, take-over + history, orphan, TUI killed), `test-board-hook` 8/8. Not driven live.

- Round 2 (feedback): restacked on #12 (was #10). ↵ on a board task → `resolve` → `actions::open`; ↵ on Terminés still toggles; ↵ in the agents panel → focus tab or `claude attach <job>` (`Session.job`). `o` → history (toolbar, after ↵). Marks `‖ ⊗ ↑` on board rows, done rows neutral. 297 tests + hook 8/8.

- Round 3 (feedback): a claim whose host is this machine (`Machine` from `uname`, before the first dot, case-insensitive) and whose folder is one of this project's checkouts is held here, links or not. `‖` only when a link proves a dead session of ours and nothing runs in the claim's folder. ↵ held here: linked live session, else a live session in the claim's folder, else resume, else start. `resolve` runs in `ProjectSync::rebuild` (`task.target`). Live check on the real machine: no `⊗` / `‖`. 325 tests + hook 8/8.

## Review

### validation · 2026-12-03

Lenses: style ✓ · elegance ✓ · structure ✓ · correctness ✓.
11 findings, 2 major. Fixed at top of stack (#13 branch): `utc()` → `humantime::parse_rfc3339` (major), unpushed branch without upstream shows `↑`, board-hook skips failed or mixed-output claims, duplicate interrupted tests merged, lock test helper. Already fixed later: history overlay gone, one `ratatui::init`, `start()` builds no command. Criteria glyphs updated to proto v7 (`‖` `⊗` `↑`). Not done, moved to follow-ups: owner + age of a held task and orphan release → #29 (major); autopilot worker state → #30. `tui-legacy/` deletion: user's, at sprint close.

## Verification

manual validation — not run by agent (`verify.mode: off`). iTerm focus and `claude` spawning: yours.

## Feedback

- Round 3 · ⊗ on #10 and #12 held by this machine · "Fix tout ça c'est vraiment inutilisable pour le moment" → defect: own claim seen as elsewhere without a link (new hook not installed yet). Review deferred. Run: yours.

- Round 2 · "Ça globalement il faut fix absolument. C'est le bordel un peu." → restacked on #12 so the test branch carries every TUI task; stubs of #11 / #12 wired to the real resolution. Review deferred. Run: yours.

### sprint test · 2026-12-03

The sprint was tested on one branch (`sprint/tui-test`). Every feedback fix from that testing, and every review fix, sits at the top of the stack on `wa/13-add-multi-select-actions` (PR #26): they build on #13 code, so they couldn't go back to their own branch (user call).
