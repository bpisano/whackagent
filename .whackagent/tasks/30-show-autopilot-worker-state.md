---
issue: 30
status: to-close
wiki: [[tui]]
note: Grilled 2026-12-03. From #14 review: links carry the agent, nothing renders autopilot workers.
created: 2026-12-03
---

## Context / Decisions

- Under an autopilot row in the agents panel, one row per task of its batch, same tree guides as subagents: `├─ ⠋ #12 Add agents panel` (coding), `├─ ✓ #13 …` (delivered: to-test / to-close), `└─ ⛔ #14 …` (blocked, back to todo with a blocked note).
- Task state from the board + lock; batch from the `/wa-autopilot` command the transcript scan already reads and the links rows.
- Technical subagents (Verify, Implement…) nest under their task when the link names it, else under the autopilot as today.
- Header row keeps `2/3`.

## Acceptance criteria

- Autopilot over #12, #13, #14 with #12 coding, #13 delivered, #14 blocked: three nested rows with `⠋`, `✓`, `⛔`, header `1/3`… per delivered count.
- A Verify subagent linked to #12 shows under #12's row.
- Snapshot of the nested autopilot; `cargo test` / clippy green.

## Implementation

stacked on: wa/13-add-multi-select-actions

- `domain/autopilot_worker.rs` (new): `WorkerState` (coding, delivered, blocked), `Worker::batch(project, autopilot)`. Batch = links rows with `session == autopilot` and an agent, unique tasks up to the progress total, sorted by key. Delivered = to-test / to-close / done; coding = its newest link still holds the lock; else blocked (no blocked note in the model: release without delivery stands in).
- `domain/session_link.rs`: `AgentId::session()` → `agent-<id>`, matches subagent transcripts.
- `sources/sessions.rs`: an autopilot's active agents are listed again, with `parent`.
- `screens/sessions_panel.rs` + `worker_row.rs` (new): `Entry::Worker`, two-level tree guides (`TREE_RAIL`, `TREE_SPACE`); subagent under its task when a link names it, else under the autopilot. Task rows are display only.
- Header: delivered / total once the batch is known, old count otherwise.
- Blocked glyph `✗` (`state_badge::BLOCKED`): `⛔` is two columns, badges only.
- Build, clippy -D warnings, cargo test green (499).

## Review

round validation (2026-12-03, at /wa-close) · lenses style ✓ elegance ✓ structure ✓ correctness ✓ · clean after 2 autofix rounds
- fixed 🟠 style: glossary Never word `worker` in types and files → `BatchTask`, `BatchTaskState`, `BatchTaskRow`, `autopilot_batch.rs`
- fixed 🟡 correctness: a new run in the same session counted the previous run's tasks → links bounded by `AutopilotProgress.since`, whole seconds
- fixed 🟡 correctness: blocked row showed ✗, criterion says ⛔ → `state_badge::BLOCKER`, title column kept after a 2-column icon
- fixed 🟡 elegance: batch rebuilt per header per frame → `BatchTask::delivered` passed through `SessionRow::with_delivered`
- fixed 🟡 elegance: `Entry` guide became an allocated String → `&'static str` constants, `Entry` Copy again
- fixed 🟡 style: autopilot tests repeated terminal setup → `draw_lines` helper
- fixed 🟡 structure: blocked badge defined in the row → state_badge.rs
- fixed 🟡 style: long `matches!` and repeated Session/Agent split → `fn session(entry)`

## Verification

round 1: manual validation — not run by agent · run: yours

## Feedback
