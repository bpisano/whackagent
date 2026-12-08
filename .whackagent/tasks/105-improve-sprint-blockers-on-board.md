---
issue: 105
status: to-close
wiki: [[tui]]
note: Sprint tasks by dependency step, ⛔/⇡ badges by task number, title never crushed.
created: 2026-12-08
---

## Context / Decisions

- Board today sorts a sprint's tasks by state, then by key (alphabetical): the order to do them in is invisible. Blocker badges are full slugs: with 2–3 blockers they eat the row and the title vanishes.
- proto: [[protos/board-blockers]] · https://claude.ai/artifact/Sasosavb77zL8A4DonNP3n (v7 = the validated layout, minus its `#n` after the title).
- **Steps** inside a sprint: step 1 = tasks with no open blocker in the sprint, step n = 1 + the highest step among its open blockers in the sprint. Ties → current key order. Cycle → don't hang, treat the loop edge as absent.
- Steps **replace** the state grouping inside a sprint. State reads from the glyph (`●` to-test, spinner coding…).
- Step number in a narrow column before the glyph, on the **first row of each step only**. Rows below without a number = same step = doable in parallel.
- Number column on the left stays as is (`#12` for board tasks). **No** `#n` after the title.
- `files` backend → that column shows the display index = position in backlog order (**tasks → Ids**), read from `{backlog}`. The TUI does not read the backlog today.
- Badge = blocker's number, never its slug: `⛔ #41` (`files`: `⛔ 3`). Several → `⛔ #46 #47`.
- Only **open** blockers show (not `done`, not `canceled`).
- Blocker delivered (`to-test` / `to-close`) → task counts as ready, badge `⇡ #41` (stacked on its branch, **git → Stacking**).
- Blocked task (an open, undelivered blocker) → title dim. Ready → normal.
- Blocker outside the sprint → still its number. Outside the board's tasks (unknown) → kept as written.
- Title always wins the row: badges get the room left, cut last. Never a title shrunk to nothing.
- Tasks in no sprint: unchanged grouping by state; badges by number, open blockers only.
- Out of scope (YAGNI): tree view, per-row step numbers, detail line under the cursor, reordering the backlog from the TUI.

## Acceptance criteria

- Sprint « Circuits » (8 tasks, chain custom → classique/créer/réordonner séance → sheet → menu/sheet exo → réordonner exos) shows in that order, `1.` before custom, `2.` before classique only, `3.` before sheet, `4.` before menu only, `5.` before réordonner exos.
- A sprint mixing states (one to-test, one coding, rest todo) keeps the dependency order; no blank gap between state groups inside it.
- A task blocked by #46 and #47 shows `⛔ #46 #47`, no slug.
- Blocker set to `done` → its badge disappears from the tasks it blocked; the one with no open blocker left turns ready (title not dim).
- Blocker set to `to-test` → the blocked task's badge reads `⇡ #n`, its title not dim.
- `files` project: number column shows each task's backlog position; badges use it (`⛔ 3`).
- 80-column terminal, task with 3 blockers and a 35-char title: full title visible.
- Task in no sprint: still grouped by state, badges by number.
- Sprint with a single step (no blocker inside) shows no step number, rows keep the normal indent.
- Step label is the bare number (1, 2…), task glyphs stay in the same column as in a sprint without steps.

## Implementation

- Steps inside a sprint by dependency: `domain/sprint_steps.rs` (`sprint_steps`), pure. Live blockers (to-test/to-close too) count for the step; a loop is cut in key order, self-blocker ignored.
- Blocker status: `domain/blockers.rs` (`Blockers { pending, delivered }`, `is_blocked`). Unknown blocker → shown as written, counts as pending.
- Board: live sprints use steps, step label on the first row of each step, rows back to back (`screens/board/sections.rs`, `task_list.rs`). Loose tasks keep the state grouping.
- Row: `⛔ #46 #47` / `⇡ #41` by number, blocked title dim (`domain_components/task_row.rs`). `Row::with_spare_badges` drops blocker badges (`⛔` first) before the title is cut; holder badge, plan bar and PR keep their old behaviour.
- `files`: `Task.display_index` from the backlog (`sources/backlog.rs`, shared link helpers moved from `actions/task_files/backlog.rs`), set in `sync/project_sync.rs`. `Task::reference()` → `3` on files, `#12` otherwise. Backlog-only reorder shows at the next re-read (not watched).
- `glyphs::STACKED = "⇡"`. Step label sits in the row indent, a 2-digit one fills it: glyphs stay in the same column in every sprint and on loose rows.
- GitHub: `list` doesn't return `blocked_by`, blockers still come from the task file copy, as before.

build ✅ · lint ✅ · tests 741/742: `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task` fails on untouched HEAD too. Worker watcher tests time out now and then (3 s channel wait), pass alone.

## Review

Round `validation` · LENSES: style ✓ · elegance ✓ · structure ✓ · correctness ✓ · base origin/main
- 🔴 [correctness] render snapshots proto_board_at_80/120/150 stale, `cargo test` red → accepted, checked vs criteria. fixed
- 🟠 [correctness] `a_sprint_without_blockers_shows_no_step_number` could not fail → asserts blank gutter + glyph column vs loose row. fixed
- 🟡 [correctness] ≥10 steps shifted glyphs → variable lead removed, label sits in `ROW_INDENT`, test with 10-step chain. fixed
- 🟡 [correctness] Implementation line out of date, feedback criteria missing. fixed
- 🟡 [style] blank line before `## UI` in generic.md. fixed
- 🟡 [style] literal `"⇡"` in row.rs test → `glyphs::STACKED`. fixed
- 🟡 [style] test helper `blocked` → `sprint_task`. fixed
- 🟡 [style] rustfmt on task_row.rs, task_list.rs tests. fixed
Clean after autofix round 2.

## Verification

manual validation — not run by agent (verify.mode: off). Every criterion has a unit or snapshot test (Circuits sprint, mixed states, `⛔ #46 #47`, done/to-test blocker, files positions, 78-col title with 3 blockers, loose tasks).

## Feedback

- `fix(#105): no step number in a sprint without blockers` → wa/105-improve-sprint-blockers-on-board
- `fix(#105): rule generic` → wa/105-improve-sprint-blockers-on-board
- `fix(#105): step number without dot, rows keep their alignment` → wa/105-improve-sprint-blockers-on-board
