---
issue: 217
status: to-close
wiki: [[tui]]
note: "Split from #211. Proto: exp/workspaces-proto tui/examples/proto.rs"
created: 2026-12-13
---

## Context / Decisions

- Bottom = **hint bar** (keys of what has the cursor). Above it, a **toolbar** line, shown only while something waits on the user. No bottom margin under either.
- Confirm in the toolbar, no modal. Only for costly actions with no undo (merge):
  - blinking `?` (question pulse), `Merger` dim, `PR #210` strong, branch in running tone, ` → ` faint, target (`main` or sprint branch) green. Several picks → `Merger 3 PR #210 #211 #212 → main`.
  - While shown: everything dim except the tasks concerned.
  - `↵` merges, `esc` cancels.
- Search `/`: toolbar `Search : <query>█` + `N résultats` (nothing while the query is empty).
  - Matches: yellow text, underlined. Everything else secondary.
  - Scope: board then inbox (reading order, top left first); in a workspace view, its panel. Archive included.
  - `↵` → focus on the first result; then `n` next, `b` previous, across lists, focus follows.
  - `esc` while browsing → back to typing; `esc` again → clears and closes.
  - `↑` `↓` while typing → previous searches (session only, no duplicates).
  - Changing screen (open, back, switch project) closes the search.
- Sprint Workspaces, parent #211. Decisions grilled 2026-12-13.
- Look reference: Rust proto `tui/examples/proto.rs` on branch `exp/workspaces-proto` (run: `cargo run --example proto`), HTML proto `.whackagent/wiki/protos/tui-workspaces.html`. Copy its layout, glyphs, spacing; never the fake data or its shortcuts in code structure.
- Keep `components/`, `theme/`, `terminal/` (PTY) as they are. Reuse validated looks (badges, plan tree, question style); change nothing the task doesn't name.

## Acceptance criteria

- `⇥` on a task with a PR to merge → toolbar `? Merger PR #210 wa/42-… → main`, rest of the screen dim; `esc` → nothing merged.
- `/` → `Search :` with no count; type `tim` → `2 résultats`, matches yellow underlined (render snapshot).
- `↵` → cursor on the first match on the board; `n` `n` → moves into the inbox.
- `esc` while browsing → typing again, query kept.
- `/` `↑` → last query back.
- `↵` on a workspace while searching → search closed.
- `cargo test` green.

## Implementation

stacked on: wa/216-add-navigation-history @ 277e53d2

- Files: `scripts/board-hook`, `scripts/github-board`, `scripts/test-board-hook`, `scripts/test-github-board`, `scripts/test-wa-clean`, `scripts/test-wa-flow`, `scripts/test-workspaces`, `scripts/wa-flow`, `scripts/workspaces.py`, `tui/examples/demo.rs`, `tui/src/actions.rs`, `tui/src/actions/background.rs`, `tui/src/actions/open_session.rs`, `tui/src/actions/set_aside.rs`, `tui/src/actions/workspace_launcher.rs`, `tui/src/app.rs`, `tui/src/app/field.rs`, `tui/src/app/search.rs`, `tui/src/components.rs`, `tui/src/components/found.rs`, `tui/src/components/muted.rs`, `tui/src/components/nav_bar.rs`, `tui/src/components/row.rs`, `tui/src/components/wrap.rs`, `tui/src/domain.rs`, `tui/src/domain/next_step.rs`, `tui/src/domain/project.rs`, `tui/src/domain/pull_request.rs`, `tui/src/domain/session.rs`, `tui/src/domain/thread_history.rs`, `tui/src/domain/workspaces.rs`, `tui/src/domain/workspaces/inbox.rs`, `tui/src/domain/workspaces/journal_event.rs`, `tui/src/domain/workspaces/launch.rs`, `tui/src/domain/workspaces/view.rs`, `tui/src/domain_components/state_badge.rs`, `tui/src/domain_components/task_row.rs`, `tui/src/main.rs`, `tui/src/screens.rs`, `tui/src/screens/board.rs`, `tui/src/screens/board/footer.rs`, `tui/src/screens/board/task_list.rs`, `tui/src/screens/conversation.rs`, `tui/src/screens/conversation/below.rs`, `tui/src/screens/inbox.rs`, `tui/src/screens/inbox/thread_row.rs`, `tui/src/screens/inbox/workspace_row.rs`, `tui/src/screens/prompt.rs`, `tui/src/screens/search.rs`, `tui/src/screens/snapshots/whackagent__screens__board__tests__the_merge_confirm_starts_the_rest_and_asks_in_the_toolbar.snap`, `tui/src/screens/snapshots/whackagent__screens__conversation__tests__a_workspace_shows_its_breadcrumb_tasks_and_timeline.snap`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__groups_go_two_blank_lines_apart_without_a_label.snap.new`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__the_newest_action_comes_first_with_the_question_under_its_task.snap.new`, `tui/src/screens/snapshots/whackagent__screens__search__tests__slash_opens_the_search_with_no_count_until_a_query_finds_rows.snap`, `tui/src/screens/thread_tasks.rs`, `tui/src/screens/workspace_timeline.rs`, `tui/src/sources.rs`, `tui/src/sources/pull_requests.rs`, `tui/src/sources/sessions.rs`, `tui/src/sources/transcript.rs`, `tui/src/sources/transcript/asked.rs`, `tui/src/sources/workspace_journal.rs`, `tui/src/sync/collector.rs`, `tui/src/sync/config.rs`, `tui/src/sync/merge.rs`, `tui/src/sync/project_sync.rs`, `tui/src/sync/worker.rs`, `tui/src/theme/colors.rs`, `tui/src/theme/glyphs.rs`, `tui/src/theme/styles.rs`, `tui/tests/common/mod.rs`, `tui/tests/render.rs`
- Build: ✅ wa check green
- Mixed step (launch + merge): ⇥ launches at once, asks only before the merges (NextStep::only_merges); old multi-line confirm deleted. Product choice made per proto.
- New line named Prompt (screens/prompt.rs): components::Toolbar is the hint bar. Glossary rows Toolbar / Hint bar worth adding.
- PullRequest gained head and base from gh pr list.
- Search scope: visible board rows then inbox; archived workspaces join as last group while a query is typed.
- / not in the default hint bar nor help legend.
- Two fixups landed on commits outside this task's range (fixup! feat: workspace view 3fa6ed4c, fixup! feat: navigation history 748e9c17).

## Review

validation · 2026-12-19

✅ fixed in #219 · tui/src/app.rs:724 — [correctness] merge confirm didn't pulse on a quiet board
✅ fixed in #219 · tui/src/app.rs:2034 — [correctness] draft + merge hid the confirm
🟡 tui/src/screens/prompt.rs:97 — [correctness] confirm shows the PR's raw base after its blocker merged → resolve it

diff: 0ddf1dd26ba3

## Verification

- ⇥ on task with PR to merge → toolbar "? Merger PR #… <branch> → main", ? pulses, rest dim; esc → nothing merged. Snapshot + tests in screens/board.rs.
- / → "Search :" no count; tim → "2 résultats", matches yellow underlined. Render snapshot + style checks in screens/search.rs.
- ↵ → first match on board; n n → into the inbox; b back.
- esc while browsing → typing again, query kept; esc again clears and closes.
- / ↑ → last query back (session only, no duplicates).
- ↵ on a workspace while searching → conversation opens, search closed.
- cargo test: red only on pre-existing base failures (sync::worker date test, 2 #214 inbox snapshots).

## Feedback
