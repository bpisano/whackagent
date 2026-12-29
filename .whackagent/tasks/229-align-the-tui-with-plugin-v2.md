---
issue: 229
status: to-close
wiki: [[tui]], [[scripts-and-hooks]]
created: 2026-12-18
---

## Context / Decisions

- `sprint/workspaces` fast-forwarded to the plugin's `v2` branch (2026-12-18). The plugin stays in dev: no release, `main` untouched. The TUI now builds against V2.
- Coupling checked against V2. Unchanged: config keys, 8 states, frontmatter, BACKLOG format, `plan-*.json`, `links.json`, `github-cache.json`, board stamps, `github-board` verbs, plugin root lookup, `/wa-task`, `/wa-autopilot`, `/wa-close`, `/wa-update`.
- **`/wa-code` is gone.** A single todo task launches `/wa-autopilot <task>` (`tui/src/domain/next_step.rs:47, 87`). `domain/session.rs:79` keeps recognising old `/wa-code` sessions only as history.
- **Workspace journal wired to V2.** #212's journal writes lived in `github-board`, `files-board`, `plane-board`, `board-hook`. V2 reshaped those and dropped `plane-board`: #212 and the branches stacked on it (#213, #214, #215, #219) conflict with `sprint/workspaces` on `scripts/plane-board` (deleted) and `scripts/test-github-board`. Resolve on #212: drop `plane-board`, keep the journal calls in the V2 scripts, then restack the others.
  - V2's `wa` claims and changes states (autopilot, feedback, close). Each of those writes the journal event with `ws` = `$WA_WORKSPACE`, same rule as the board scripts.
- **Autopilot progress, one task.** V2 codes a lone task in the `wa-captain` itself: no `wa-implementer` subagent. Progress comes from `plan-<key>.json` (steps, current), not from counting implementers (`sources/sessions.rs:430-505`). Several tasks: implementers still land in the session's own `subagents/` folder (checked on a Courriel run), with `parentAgentId` = the captain.
- **Files backend numbers.** Show the task's `id:` field, as the plugin does (`3 · …`), not the backlog position (`sources/backlog.rs:60`). A task without `id:` → no number.
- **Plane backend removed from the TUI** (`sources/board_script.rs:17, 90`): V2 has no `plane-board`. `tasks.backend: plane` → the TUI says the backend is unsupported, one line, never a crash.
- `to-close` + open PR → the TUI still offers the merge: V2's close ends on "PR ready, merge it".

## Acceptance criteria

- [ ] A todo task launched alone from the TUI starts `/wa-autopilot <task>`; no `/wa-code` anywhere in launches.
- [ ] `sprint/workspaces` merges cleanly into #212 and each branch stacked on it; `scripts/plane-board` gone from all of them.
- [ ] A V2 autopilot launched from the TUI: its task's claim and each state change show in the workspace timeline (journal events carry the workspace id).
- [ ] A one-task autopilot shows its plan progress (step i of n) in the inbox while it codes.
- [ ] Files backend: the board shows each task's `id:` number, the same the plugin prints.
- [ ] A project on `tasks.backend: plane` opens with one line saying the backend is unsupported.

## Implementation

- Files: `tui/src/domain/backend.rs`, `tui/src/domain/sync_trouble.rs`, `tui/src/domain/task.rs`, `tui/src/sources.rs`, `tui/src/sources/backlog.rs`, `tui/src/sources/board_script.rs`, `tui/src/sources/files.rs`, `tui/src/sources/plane.rs`, `tui/src/sources/project_config.rs`, `tui/src/sources/task_source.rs`, `tui/src/sync/collector.rs`, `tui/src/sync/config.rs`, `tui/src/sync/project_sync.rs`, `tui/src/sync/trouble.rs`, `tui/src/sync/worker.rs`, `tui/tests/snapshots/render__a_launched_draft_spins_among_the_grilled.snap.new`, `tui/tests/snapshots/render__proto_board_at_120_columns.snap.new`, `tui/tests/snapshots/render__proto_board_at_150_columns.snap.new`, `tui/tests/snapshots/render__wide_screen_shows_every_agent_beside_the_board.snap.new`
- Build: ✅ wa check green
- Restacked locally (not pushed): 212 0fe2461b, 213 45dce414, 214 83ae3dd3, 215 75b1eef6, 219 879da48a.
- Pre-existing red: sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task (date-dependent fixture, mergedAt 2026-12-01), red on base too.
- Pre-existing red on 212/213/215/219: 4 render snapshots in tests/render.rs; test-wa-flow "close from the task branch: stored base" red without the change.
- "step i of n" read as the plan tree (validated inbox look), not a literal count.

## Verification

- Lone todo task starts /wa-autopilot <task>: already true on V2 base (next_step.rs:47, tests); /wa-code only in history recognition and fixtures.
- sprint/workspaces merged into #212, then 212→213, 213→214/215, 212→219, merge commits; scripts/plane-board gone on all.
- V2 autopilot state changes journaled: wa-flow set_state() writes a state journal line with ws=$WA_WORKSPACE (on #212), test-wa-flow covers it.
- One-task autopilot plan progress in inbox: plan tree under the task row (on #214), test a_task_coded_alone_shows_its_plan_from_the_running_step.
- Files board shows id: only, no backlog fallback; test a_files_task_without_id_shows_no_number.
- tasks.backend: plane → one line "backend non supporté"; test a_plane_project_says_its_backend_is_unsupported.

## Review

validation · 2026-12-19

🟡 templates/config.md:47 — [correctness] template still offers plane → drop it on v2

diff: c9ffdc538773

