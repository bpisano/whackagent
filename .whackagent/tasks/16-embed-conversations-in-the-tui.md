---
issue: 16
status: to-test
wiki: [[tui]]
note: From /wa-proto TUI (v5): Enter opens the conversation inside the TUI.
created: 2026-12-02
---

## Context / Decisions

proto: [[protos/tui]] · https://claude.ai/artifact/7SyqsVVkDL2t5SmdREPb8G

- ↵ opens the conversation inside the TUI, under the nav bar. The legacy prototype left the TUI: AppleScript focus on the iTerm tab, or `claude attach` after restoring the terminal.
- Nav stays: logo, project (its color), `#n title` secondary, `⌃Z quitter` at the far right.
- Embedded pseudo-terminal: `portable-pty` for the process, `tui-term` / `vt100` to draw it. Resize follows the window.
- `⌃Z` detaches and returns to the board; it never kills the conversation. So every conversation the TUI starts is a `claude --bg` session and the PTY only runs `claude attach <job>`. Check that resuming an ended session can run as `--bg` (`--resume` + `--bg`); else find the workaround before coding.
- Interactive session owned by an iTerm tab: cannot get a second client → ↵ focuses that tab (legacy behavior).
- `⌃Z` is taken by the TUI: no Claude suspend from an embedded conversation. Accepted.
- Target resolution (which session, resume or new command) comes from #14.

## Acceptance criteria

- ↵ on a task with a live `--bg` session shows it under the nav bar; typing reaches Claude.
- `⌃Z` returns to the board; the agent still shows as running in the panel.
- ↵ again on the same task shows the same conversation, history intact.
- ↵ on an ended conversation resumes it embedded.
- ↵ on a session living in an iTerm tab focuses that tab; the TUI stays on the board.
- Resizing the window redraws the conversation at the new size.

## Implementation

stacked on: wa/14-link-conversations-to-tasks @ 24de1eb

- ↵ on a background target → `claude attach <job>` in an embedded PTY under the nav bar (`terminal/pty_session.rs`, `terminal/keys.rs`, `screens/conversation.rs`; portable-pty 0.9, tui-term 0.2, vt100 0.15). Nav: logo, project in its color, `#n title` secondary, `⌃Z quitter` right.
- Every conversation the TUI starts is `--bg`: new → `claude --bg --session-id <uuid> "<command>"` in the project root; ended → `claude --bg --resume <id>` in its cwd (`claude --help`: supported). Job = first 8 chars of the session id (checked in `~/.claude/jobs/`); `claude --bg` output never parsed.
- ⌃Z hangs up the PTY client (SIGHUP, before portable-pty's drop newline), never kills the job; `attach` exiting also returns to the board. ⌃C goes to the conversation.
- Same task ↵ again → the job remembered for it, unless a live tab or live `--bg` job wins. iTerm-owned interactive session → focus the tab, stay on the board.
- Resize fits PTY + parser before each draw. Errors → `Msg::OpenFailed` notice, back to the board.
- Keys: UTF-8, control bytes, arrows (application cursor mode + xterm modifiers), ⌘/⌥ forms as the text field.
- Proof: clippy clean, build ✅, 243 tests (PTY with `sh -c`: drawn output, typing, resize via `stty size`, end detected, no newline on close; app transitions; exact `claude --bg` commands).
- Manual (needs real Claude): `--bg --session-id` accepted, embedded typing, ⌃Z keeps agent running, history intact on re-open, resume embedded, iTerm focus, resize, `attach` exits on SIGHUP.

- Round 2 (feedback): restacked on the new #14 (on #12 on #11). ↵ on a board task and ↵ on a panel agent both open background sessions embedded; Focus keeps the iTerm path. One job id (`SessionId::job()`). No tick in a conversation. `Msg::Resize` → `Flow::Resize` fits PTY + parser (one mechanism). Screen margin kept on the conversation. 337 tests.

## Review

## Verification

manual validation — not run by agent (`verify.mode: off`). Needs a real Claude, see Implementation → Manual.

## Feedback

- Round 2 · "Ça globalement il faut fix absolument. C'est le bordel un peu." → restacked on #14 so the test branch carries every TUI task. Review deferred. Run: yours.
