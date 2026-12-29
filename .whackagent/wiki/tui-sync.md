# TUI sync and CPU

How [[tui]] gets data, stays cheap. Code: `tui/src/sync/`, `tui/src/sources/`.

## Sync

- Tracks added projects only (`tabs.json` roots → [[tui#projects]]). No discovery from sessions/transcripts. Tab added/removed → worker told at once; removed keeps last shown, for re-add.
- Config changed since tracked (`/wa-setup` wrote it, readable at last) → project re-tracked. No config → root watched for `.whackagent` to appear.
- Import view's home folder scan runs on own thread, outside sync worker.
- Local files refresh on change, not timer (`sources/watch.rs`, `notify`): workspace journal, task files, plan files, transcripts. Journal line or `status:` edit shows in <200 ms.
- Polling only for outside data (`sync/config.rs` `Ttls`): board (`github-board list`, `git fetch`) 30 s, `gh pr list` 20 s, releases 6 h. Sessions also re-read at PR interval: killed process writes no file. No sessions/git timers.
- Snapshot cache shown at launch, then replaced by sync.
- `↑` on task = branch has unpushed commits (`sync/unpushed.rs`). Changed/untracked files never light it. Worktrees with unmoved branch keep answer a while, re-read in turns.
- Files backend shows task's `id:`, like plugin. No `id:` → no number.
- Autopilot progress: one task → `plan-<key>.json`; several → implementers in session's `subagents/` folder.

## CPU rules

- No database: JSON comes from sources we don't own. Parse only what changed:
  - `sources/file_cache.rs`: file re-parsed only when stamp (mtime, size) changes. Used by sessions, agent meta.
  - `board_script::list`: raw output same as last → no parse, merge, event.
  - Transcripts update incrementally.
- Dev profile builds deps at `opt-level = 3` (`tui/Cargo.toml`), own code stays fast to compile.
- Main loop event-driven: one blocking channel (keys, pty output, worker messages, ticks). Nothing to draw or received → thread sleeps. Animation tick redraws only when visible frame changes, max 10 Hz.
- Guard = `tui/tests/budget.rs`: big board frame (500 tasks, 50 sessions) drawn within time budget in dev build. Deterministic, no CPU % script.
- Red snapshot test leaves no `.snap.new` file git sees.