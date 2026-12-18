---
issue: 229
status: todo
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
