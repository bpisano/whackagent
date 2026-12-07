---
issue: 64
status: to-close
wiki: [[tui]]
note: actuellement je ne peux pas annuler plusieurs taches avec la selection multiple
created: 2026-12-07
---

## Context / Decisions

> actuellement je ne peux pas annuler plusieurs taches avec la selection multiple

- On a `files` project, `x` (cancel) and `s` (sprint) are hidden and do nothing: both are `Needs::Board`, and `board_targets` keeps only numbered tasks. No helper script exists for `files`.
- Builds on #61 Run each task's next step with Tab: it rewrites the same footer (`Slot::Board`) and board keys. Code on top of it.
- The TUI writes the task files itself, in Rust. No new script, no `claude --bg`. The file watcher refreshes the board.
- Write code lives under `actions/`, next to the board script path: `Action::Cancel` and `Action::SetSprint` pick the board script or the file write by backend.
- Cancel on `files`, for each target task:
  - frontmatter `status: canceled`
  - last line of `## Context / Decisions`: `- Canceled <YYYY-MM-DD> : <reason>` (local date)
  - its `{backlog}` line moves to the top of `## Canceled`
- Sprint on `files`, for each target task:
  - frontmatter `sprint: <Sprint>`
  - its `{backlog}` line gets `· <Sprint>` after the link, replacing an older sprint
- Paths from the project config (`paths.tasks`, `paths.backlog`), defaults as in `reference/tasks.md`.
- A task file or backlog line missing → that task fails, the notice says which, the others still apply.
- Targets: same as the board (selection, else the cursor's live task). `x` and `s` show in both toolbars on `files` projects.
- Sprint completion (`⇥`) works as on the board.
- No migration: same stored format the skills already write.

## Acceptance criteria

- On a `files` project, the toolbar and the selection toolbar show `s sprint` and `x annuler`.
- Pick 3 tasks, `x`, type a reason, `↵` → each task file has `status: canceled` and the dated reason line at the end of `## Context / Decisions`. Their backlog lines sit under `## Canceled`. The board drops them within a second.
- With no selection, `x` cancels the task under the cursor only.
- Pick 2 tasks, `s`, type `Login refacto`, `↵` → both files have `sprint: Login refacto`, both backlog lines end with `· Login refacto`, the board groups them in that sprint.
- `s` on a task already in a sprint replaces it: one `· <Sprint>` on its line.
- A task whose file was deleted → notice names it, the other picked tasks still change.
- GitHub projects behave as before.

## Implementation

- `s` / `x` show in both toolbars on `files` (`Slot::Board` removed). Targets: selection, else cursor's live task (`changeable_targets`).
- `Action::SetSprint` / `Action::Cancel` + `Purpose` take `TaskKey`. Board backends → script, `files` → `actions/task_files/` (`TaskFiles`: `task_file.rs`, `backlog.rs`, `lines.rs`).
- Cancel: `status: canceled`, `- Canceled <date> : <reason>` last line of `## Context / Decisions`, backlog line → top of `## Canceled` (section added if missing).
- Sprint: `sprint:` set or replaced, backlog line `· <Sprint>` replacing an older one, moved right after the last line of that sprint in its section.
- Each task checked in full before writing. Missing file, backlog line or Context heading → that task untouched, notice names it, others apply.
- `paths.backlog` read from config (default `.whackagent/BACKLOG.md`). Date from `date +%Y-%m-%d` through `Runner`.
- Writes the copy the board shows (`FilesSource::paths`, same pick as the board: own branch's worktree, else main checkout, else newest). Backlog stays in the main checkout.
- build ✅ (lint-skills, clippy -D warnings, release build) · tests ✅ (600 unit + 12 render + 1).

## Review

validation · 2026-12-07 · base origin/main · LENSES style ✓ elegance ✓ structure ✓ correctness ✓
- 🟠 correctness task_files.rs: wrote only the main checkout's copy, board shows the own-branch one → writes the copy the board shows · fixed
- 🟡 correctness backlog.rs: sprint line left in place, sprint split → moved next to its sprint · fixed
- 🟡 elegance actions.rs: `DATE` tuple → `DATE_COMMAND` / `DATE_FORMAT` · fixed
- 🟡 correctness task_files.rs: unreadable notice dropped the io reason, FR/EN mix → `tâches illisibles : <path> (<reason>)` · fixed
- clean after 3 autofix rounds

## Verification

manual validation — not run by agent (verify.mode: off)

## Feedback
