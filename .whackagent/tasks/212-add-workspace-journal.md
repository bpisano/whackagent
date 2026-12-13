---
issue: 212
status: todo
wiki: [[scripts-and-hooks]], [[tui]]
note: "Split from #211. Proto: exp/workspaces-proto tui/examples/proto.rs"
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

## Review

## Verification

## Feedback
