---
issue: 199
status: to-test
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

## Implementation

- Files: `tui/Cargo.toml`, `tui/src/actions/open_session.rs`, `tui/src/main.rs`, `tui/src/screens/board/task_list.rs`, `tui/src/sources/board_script.rs`, `tui/src/sources/github.rs`, `tui/src/sources/plane.rs`, `tui/src/sources/sessions.rs`, `tui/src/sources/sessions/file_cache.rs`, `tui/src/sources/task_source.rs`, `tui/src/sync/collector.rs`, `tui/src/sync/merge.rs`, `tui/src/sync/project_sync.rs`, `tui/src/sync/worker.rs`, `tui/src/terminal/pty_session.rs`, `tui/tests/budget.rs`, `tui/tests/snapshots/render__a_launched_draft_spins_among_the_grilled.snap`, `tui/tests/snapshots/render__proto_board_at_120_columns.snap`, `tui/tests/snapshots/render__proto_board_at_150_columns.snap`, `tui/tests/snapshots/render__wide_screen_shows_every_agent_beside_the_board.snap`
- Build: build ✅ · tests ✅
- CPU % was not measured, before or after: verify.mode is off and there is no allowed way to drive the TUI. The two '< 1 % CPU' criteria are unproven, and brick 7 (profiling, ## Implementation) is not done.
- Risk on the CPU criterion: with a running agent on the board, the spinner still redraws up to 10 times a second. That may stay above 1 % on a dev build.
- The unchanged build is kept at tui/target/whackagent-before for a before/after comparison with `ps` and `sample`.
- 4 failing tests in tests/render.rs: proto_board_at_120_columns, proto_board_at_150_columns, wide_screen_shows_every_agent_beside_the_board, a_launched_draft_spins_among_the_grilled. The first three expect the old inbox icon where the code now draws ? or ✗. The fourth differs in the conversation layout.
- They fail the same way with every board section drawn, so the board change doesn't cause them. They were not run on a clean HEAD. Snapshots left untouched: accepting them is your call.
- Fixed one unrelated test in sync/worker.rs that also failed before the change: its merged PR was dated 2026-12-01, past the 7-day window for done tasks. It is now dated from now.
- The git worktree tests in sync/worker.rs are flaky: one failed once with 'Directory not empty' on the unchanged code.
- Render budget: the 500-task board drew in about 68 ms, so the board now draws only the sections in view.
- links.json (every 2 s) and `gh pr list` (every 20 s) are still parsed each time. Gate them only if a `sample` shows them.
- `cargo fmt` was not run (it needs approval).
- Fix round 1: updated 4 outdated snapshots. Commit a4e3ff8a added the ? and ✗ inbox icons and a475b4d6 added the task panel on every conversation, neither updating them. No app code changed in this round.
- Also fixed one outdated test in sync/worker.rs: its merged PR was dated 2026-12-01, past the 7-day window for done tasks. It is now dated from now.

## Verification

- Build and tests are the proof, no runtime check.

