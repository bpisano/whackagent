---
issue: 199
status: todo
wiki:
note: TUI hit 90% CPU several times, 25% constant at rest (dev build). Terminal app: must never lag.
created: 2026-12-12
---

## Context / Decisions

> TUI à 90% CPU plusieurs fois hier, 25% constant au repos. App terminal : doit être hyper optimisée, jamais lagger.

- Measured on dev build (`target/debug/whackagent`): ~20% CPU idle, board open, agents running. `sample` → hot paths: serde_json parse in `sync/collector` fetches (`board_script::list` → `Vec<Ticket>`), session/agent meta parsing, `components::row` render.
- Target = dev build. Release must be at least as good.
- **No database.** JSON comes from sources we don't own (`gh` / `github-board` output, Claude session + agent files). DB = copy to keep in sync, sources still parsed. Fix = parse only what changed:
  - `sources/sessions.rs`: agent `meta.json` and session files re-read + re-parsed every scan → gate on mtime (+ size), keep the parsed value.
  - `sources/board_script.rs` `list`: raw output identical to previous → skip parse and merge, no event.
  - Transcripts already incremental (`Transcript::update`): keep.
  - Same rule for any other source the profile shows re-parsing unchanged input.
- **Dev profile**: `tui/Cargo.toml` → `[profile.dev.package."*"] opt-level = 3`. Deps (serde, ratatui) optimized, own code stays fast to compile.
- **Main loop event-driven** (`tui/src/main.rs`):
  - One blocking channel: keys, pty output, worker messages, ticks. No 4 ms `event::poll` busy loop in conversation, no 30 ms wakeups at rest.
  - Animation tick redraws only when a visible frame changes, max 10 Hz.
  - Nothing to draw, nothing received → thread sleeps.
- **Regression guard** = budget tests in `cargo test` (deterministic, not a CPU % script):
  - fixture: board 500 tasks + 50 sessions.
  - one render < 16 ms (dev build).
  - scan with nothing changed → zero file re-parsed (counter on the parse path).
- Profile before and after (`sample <pid>`), note the numbers in `## Implementation`.
- Out of scope: new caching layer, rewrite of sync architecture, `tui-legacy/`.

## Acceptance criteria

- Dev build, board open with ≥ 1 running agent, no conversation, no input: `ps -o %cpu` averaged over 60 s < 1%.
- Same, conversation open and idle: < 1%.
- During a board / PR sync: keys answer at once, no frame blocked > 16 ms.
- Scrolling a 500-task board: no visible lag.
- `cargo test` has the budget tests: render of 500 tasks + 50 sessions < 16 ms, unchanged scan → 0 re-parse. Both green.
- Board, sessions, PR states still refresh as before (new task, agent status change, merged PR show up within their TTL).
