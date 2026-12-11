---
issue: 150
status: to-close
wiki: [[tui]], [[scripts-and-hooks]], [[glossary]]
note: Split from #148 Add TUI inbox.
created: 2026-12-09
---

## Context / Decisions

- Proto: [[protos/148-add-tui-inbox]] · https://claude.ai/artifact/GkTwtLKjbhPvQBYnFNTbaS (v14).
- Need: trace what happened to the thread's tasks: grill, coding rounds, feedbacks, review, merge, requests.
- Right panel of the thread view, under `Tâches`: `Historique`, one entry per session that touched one of the thread's tasks, newest first.
  - Entry line: type icon + command (`/wa-task`, `/wa-code`, `/wa-autopilot`, `/wa-feedback`, `/wa-close`). A request or a feedback adds its summary in gray, no quotes. No date, no other label.
  - Under it, a `├─` / `└─` tree of the tasks it touched: `#n` and title, and at the far right state icons `from → to` (e.g. `✎ → ○`). No state change → no icon, the title takes the full width.
  - Icons: feedback = loop `nf-md-sync`, close = PR `nf-oct-git_pull_request`, others as the inbox. `done` has no state icon in the TUI: history shows a gray `✓`.
- `↑↓` in the panel walks the history, `↵` opens the entry's conversation.
- Source: no new store. `links.json` + `gh` + the first message of each session.
  - Links gain `from` and `to` states. `links.json` is a cache: no migration.
  - A plugin hook records them for both backends: after an Edit or Write of a `{tasks}` file whose `status:` changed, it writes `from → to` with the session. `files` and `github` behave the same.
  - `create` writes a link (shared with #148).
  - A merge done outside Claude (board merge pass) comes from `gh`: a PR entry with no conversation.
- A close or merge launched from the board is its own session: it shows as a thread in the inbox and as an entry in the history of every thread holding its tasks.

## Acceptance criteria

- An autopilot thread's history lists `/wa-autopilot` on top, with each task it coded and `○ → ●` for delivered ones.
- After `/wa-feedback 134 brief trop long`, the history of #134's threads shows `/wa-feedback brief trop long` on top, `#134` under it, no state icon.
- On a `files` project, a `/wa-task` grill shows in the history as `✎ → ○`, as on a `github` project.
- A PR merged with the board merge pass shows as a PR entry, `to-close → ✓`, with no conversation to open.
- `↵` on a history entry opens that session's conversation.
- A request that created a draft shows in the history with its summary in gray and `→ ✎`.

## Implementation

stacked on: wa/149-add-thread-view @ c71cdc0

- Hook: `board-hook` post-tool handles Edit / Write / MultiEdit of a `{tasks}` file (worktree or main checkout). Old status from `tool_response.originalFile`, else Write `type: create` = new, else Edit read back via `old_string`. Unknown → no row. Records `event: state` rows with `from` / `to` (`session_links.record_states`, `task_key` = number else slug). `hooks/hooks.json` matcher `Edit|Write|MultiEdit`.
- Push / merge in a session: reconcile changes recorded as state rows (`/wa-close` merge → `to-close → done`).
- `/clear` takeover moves only claim / release / clear / open rows; state + create rows stay with their session.
- TUI: `LinkEvent::State` (non-lock), `StateChange { from, to }` + `across()`; links.rs reads optional `from` / `to`, task = number or slug. `Session.command`, `Session.request` (first command args minus task refs, else first typed line).
- History: `domain/thread_history.rs` `HistoryEntry::history(project, session)`: one entry per known top-level session linked to the thread's tasks, newest first; merged PRs → PR entry `→ done`, skipped when a session already moved it.
- Pane: `screens/thread_history.rs` under `Tâches` (`Historique`, only with entries). Icons feedback U+F04E6, close / PR U+F407. Request + feedback words in gray. `from → to` right, `→ ✎` new, gray `✓` done. `↑↓` / `j k` select, `↵` opens the session (own entry → back to Claude, PR entry → nothing). Tasks get rows first.
- README TUI paragraph.
- Notes:
  - Older TUI builds fail to read links.json with `state` / slug rows (cache, no migration; plugin + TUI ship together).
  - Entry needs its session known (live or ended ≤ 7 days).
  - Canceled task → dim `✗`. PR entry label `PR #n`.
  - Nav bar in Tasks focus at 102 cols: 5 shortcuts push out project + title, last cut to `ctrl+z quit`.
  - Glossary gap: Historique / History.

## Review

### Round validation · 2026-12-10

Scope: `874b794..HEAD` (stacked on wa/149-add-thread-view), with `fix(#148)` 4f049d6 (applies nowhere lower in the stack). LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓

- 🟠 [correctness] `board-hook` github feedback claim + push showed `◐ → ●` → autofix: `op_claim` records its move as `from`/`to` on the claim row; claim + push cancel out. Same in plane-board. Fixed.
- 🟠 [correctness] `board-hook` files feedback round left no history → autofix: task-file edit without status move writes one `touch` row (`LinkEvent::Touch`). Fixed.
- 🟡 [correctness] `board-hook` failed reconcile lost the moves it made → autofix: stdout parsed on error too, error still logged. Fixed.
- 🟡 [elegance] `conversation.rs` `Panel::new("")` + hand-built rect → autofix: `Panel::untitled()`. Fixed.
- 🟡 [elegance] `secondary: bool` threaded through rows → autofix: rows take `ThreadLevel`. Fixed.
- 🟡 [style] missing docstrings `link_row`, `status_in` → autofix: added. Fixed.

Verdict: clean.

## Verification

- lint-skills ✅ · clippy `-D warnings` ✅ · build ✅
- `cargo test`: 842 ✅, 1 ❌ known date-bound `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task` (fails on base).
- `scripts/test-board-hook` ✅ · `scripts/test-github-board` ✅
- Runtime check: off.
