---
issue: 110
status: to-close
wiki: [[tui]]
note: Plan always shown, not only on the highlighted row. Plan bar and step marker in secondary, not blue.
created: 2026-12-08
---

## Context / Decisions

> Plan always shown, not only on the highlighted row. Plan bar ▰▱ and ▸ marker in secondary (dim), not blue.

- proto: [[protos/110-show-task-plan-always]] · https://claude.ai/artifact/PsuuJhTpnbhU6jZ5JiAnUR (v5)
- Plan steps drawn under **every** row with a plan (working, asking, interrupted), not only the cursor row. Rows without plan unchanged. Lock elsewhere → still no plan.
- Folded (default): current step + every upcoming step. No cap on upcoming count.
- `o` on the cursor row → unfolds: done steps too (dimmed, crossed out) above the current one. `o` again → folds. Row without plan → nothing. Unfold state in memory only, not saved.
- `o` in the toolbar (`o plan`) and in help, section Actions.
- Cursor moves task row to task row, skips step lines. Highlight on the task row only, step lines never get `SELECTED_ROW` (drop the `buf.set_style(steps, …)` in `task_row.rs`).
- Tree like sub-agents in the agents panel: `├─` before each step, `└─` before the last shown, `Tone::Faint`, glyphs `TREE_BRANCH` / `TREE_LAST`.
- Alignment: step title starts in the task title column. Marker one gap before it, tree glyph before the marker (branch starts under `#`).
- Colors:
  - plan bar done cells `▰` → `Tone::Dim`; left cells `▱` → `Tone::Faint`. No more `Tone::Running` there.
  - current step marker `▸` → foreground (text) tone, not `Running`.
  - `?` (asking) and `‖` (interrupted) markers keep their state tones.
  - upcoming step titles → `Tone::Dim`; current step title → foreground.
- Board height: `Block::height` / steps height count plan lines of every planned row, not only the cursor's; scroll keeps the cursor row on screen.

## Acceptance criteria

- `--render` with two working tasks with plans: both rows show their current + upcoming steps under them, cursor on neither.
- Plan of 4 steps, 1 done, folded: 3 step lines (current with `▸`, 2 upcoming dim), done step absent.
- Cursor on that row, `o`: 4 step lines, first crossed out dim. `o` again: back to 3.
- `↓` from a planned row lands on the next task row, never on a step line.
- Cursor row: only its title line has the selection background; step lines under it keep the board background.
- Step lines start with `├─`, last one `└─`, in faint color.
- Step title first char in the same column as the task title first char.
- Plan bar: `▰` cells dim, `▱` cells faint, no blue. `▸` in foreground color.
- Asking task: current step marker `?` in question color. Interrupted: `‖` in warning color.
- Toolbar shows `o plan`; help lists `o` under Actions.
- Task held on another machine: no step lines.
- Plan bars right-aligned in one column before the PR, no step count; past 10 steps the count stands in for the bar.
- A row missing a plan bar or PR keeps the others' columns in place.

## Implementation

- Steps drawn under every row with a plan, folded by default: running step + every upcoming one. Unfolded: done steps first, dim, crossed out.
- Tree `├─` / `└─` faint before each step, step title in the task title column, marker one cell before it.
- `▸` in foreground, `?` / `‖` keep their state tones. Bar: `▰` dim, `▱` faint.
- Selection background on the title line only.
- `o` folds / unfolds the cursor row's plan, per project, in memory. Toolbar `o plan` only on a planned row, help under Actions.
- Plan all done: folded shows no step line, unfolded shows the done steps.
- Files: `tui/src/domain/plan.rs` (`done`, `upcoming`), `tui/src/components/badge.rs` (`followed_by`), `tui/src/components/row.rs` (`tight`), `tui/src/domain_components/task_row.rs`, `tui/src/screens/board/task_list.rs`, `tui/src/screens/board.rs`, `tui/src/screens/board/footer.rs`, `tui/src/screens/help.rs`, `tui/src/app.rs`, snapshots.
- Proof: lint-skills + clippy `-D warnings` + release build green. `cargo test` 785 passed, 1 failed: `sync::worker::tests::sibling_branch_copies_and_a_merged_task_file_change_no_task`, fails without this change too.

## Review

- round validation @ 901f0ed : 🟡 footer.rs:150 [elegance] Plan slot checked focus twice → fixed (autofix). ✅ review clean (style · elegance · structure · correctness)

## Verification

manual validation — not run by agent

## Feedback

- fix(#110): plan bar, count and PR line up in columns → wa/110-improve-plan-display-on-board
- fix(#110): plan bars right-aligned, no step count → wa/110-improve-plan-display-on-board
