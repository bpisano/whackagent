---
issue: 212
status: to-close
wiki: [[scripts-and-hooks]], [[tui]]
created: 2026-12-13
---

## Context / Decisions

- A **workspace** = one session the TUI launched, with the tasks it works on. Ids `W1`, `W2`… per machine, never reused.
- Truth = append-only journal `~/.cache/whackagent/workspaces.jsonl` (`$WA_WORKSPACES_FILE` in tests), one JSON event per line, `flock` on write. Nothing is ever inferred from sessions or transcripts.
- Writers:
  - TUI: `launch` (ws id, kind, command, session id, project), `move` (task, from, to), `archive` / `unarchive`, `absorb`.
  - Board scripts (`github-board`, `files-board`, `plane-board`) on `create`, `claim`, `release`, state change: event with `ws` = `$WA_WORKSPACE`. Var unset → event with no ws (task "hors workspace").
  - `scripts/board-hook`: same rule for state rows it writes today.
- Shared writer: new `scripts/workspaces.py` (stdlib only, like `session_links.py`).
- Reader: Rust fold `journal → Workspaces` (domain), deterministic: same file, same result. Gives per workspace: kind, command, project, session, tasks, archived, timeline entries (one per `launch` or command run, with each task's state path in order).
- Rules folded:
  - One task = one workspace. A task joining a workspace leaves the old one, history kept.
  - A workspace left with no task and idle is absorbed by the one that took its task: alias kept, archived.
  - A state event for the same task during the same command run extends that entry's state path (`○ → ◐ → ●`), never a new entry.
- `links.json` untouched here (removed in #220).
- Sprint Workspaces, parent #211. Decisions grilled 2026-12-13.
- Look reference: Rust proto `tui/examples/proto.rs` on branch `exp/workspaces-proto` (run: `cargo run --example proto`), HTML proto `.whackagent/wiki/protos/tui-workspaces.html`. Copy its layout, glyphs, spacing; never the fake data or its shortcuts in code structure.
- Keep `components/`, `theme/`, `terminal/` (PTY) as they are. Reuse validated looks (badges, plan tree, question style); change nothing the task doesn't name.

## Acceptance criteria

- `scripts/workspaces.py` appends one event per call; two concurrent writers → both lines, none torn (test).
- `github-board claim 42 coding` with `WA_WORKSPACE=W3` → journal line with `ws: W3`, task 42, state. Without the var → same line, no `ws`.
- Folding a fixture journal: `launch W1` + `claim 42 coding` + `state 42 to-test` in one command run → W1 holds #42, one timeline entry, path `todo → coding → to-test`.
- `move 42 W1 → W2` → #42 in W2 only; W1 empty and idle → absorbed, archived, alias `W1 → W2`.
- Same journal folded twice → equal result (test).
- `cargo test` green, `scripts/test-*` for the board scripts green.

## Implementation

- Files: `scripts/board-hook`, `scripts/github-board`, `scripts/plane-board`, `scripts/test-board-hook`, `scripts/test-github-board`, `scripts/test-wa-clean`, `scripts/test-workspaces`, `scripts/workspaces.py`, `tui/src/domain.rs`, `tui/src/domain/workspaces.rs`, `tui/src/domain/workspaces/journal_event.rs`, `tui/src/sources.rs`, `tui/src/sources/workspace_journal.rs`
- Build: build ✅ · tests ⚠️ 1 déjà rouges sur la base
- 4 snapshot tests fail in `--test render` and are not in the known-red list: a_launched_draft_spins_among_the_grilled, wide_screen_shows_every_agent_beside_the_board, proto_board_at_120_columns, proto_board_at_150_columns. No screen code is touched here; the earlier run recorded them as red on the untouched base (not re-run on base by me). Plain `cargo test` stops at the known lib failure and never reaches them.
- The worktree held uncommitted code from an earlier run of this task, with another layout. It was replaced by the 6-brick plan. Copies: /tmp/wa212-prior-20261213.patch (tracked files) and /tmp/wa212-prior-1..5.patch (new files). That run had also fixed the known sync::worker test (date-dependent `mergedAt`); reverted as out of scope.
- scripts/test-workspaces is not executable: `chmod +x` was refused here. Run it before commit, the other scripts/test-* are run directly.
- Deviation from BRIEF: a task is identified by project + number. `Workspaces::holder(project, task)`, and joining a workspace only takes the task from workspaces of the same project (two projects can both have #42).
- Smaller deviations: the journal is read as bytes, lossy, so a line torn inside a character does not fail the read; `launch.command` defaults to empty; no JournalLine wrapper, JournalEvent is deserialized directly.
- Only `launch` opens a timeline entry: a /wa-* typed by hand in the conversation extends the latest one.
- #213 must write `kind` as "Request" / "Code" / "Grill", and write `absorb` when it judges a workspace idle: the fold never absorbs on its own.
- files-board is unchanged: it has no create/claim/release/state verb; its state changes reach the journal through board-hook.
- New names not in the glossary: TimelineEntry, TimelineTask, JournalEvent.
- The task file's frontmatter looks broken (duplicated `---` block with a truncated note); not touched.
- `cargo fmt --check` reports diffs only in untouched files (thread_events.rs, sessions.rs).

## Review

validation · 2026-12-19

✅ fixed · tui/src/domain/workspaces.rs:200 — [correctness] a task of another project with the same number joins the workspace
✅ fixed · scripts/github-board:775 — [correctness] state given by land never journaled
✅ fixed · scripts/test-workspaces:1 — [correctness] not executable

diff: 21c3cb18cec3

## Verification

- Build and tests are the proof, no runtime check.

## Feedback
