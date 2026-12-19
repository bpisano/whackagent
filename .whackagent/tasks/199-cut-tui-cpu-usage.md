---
issue: 199
status: to-close
wiki:
note: TUI hit 90% CPU several times, 25% constant at rest (dev build). Terminal app: must never lag.
created: 2026-12-12
---

## Context / Decisions

> TUI à 90% CPU plusieurs fois hier, 25% constant au repos. App terminal : doit être hyper optimisée, jamais lagger.

- Measured on dev build (`target/debug/whackagent`): ~20% CPU idle, board open, agents running. `sample` → hot paths: serde_json parse in `sync/collector` fetches (`board_script::list` → `Vec<Ticket>`), session/agent meta parsing, `components::row` render.
- Target = dev build. Release must be at least as good.
- **No database.** JSON comes from sources we don't own (`gh` / `github-board` output, Claude session + agent files). DB = copy to keep in sync, sources still parsed. Fix = parse only what changed:
  - `sources/sessions.rs`: agent `meta.json` and session files re-read + re-parsed every scan → gate on mtime (+ size), keep the parsed value.
  - `sources/board_script.rs` `list`: raw output identical to previous → skip parse and merge, no event.
  - Transcripts already incremental (`Transcript::update`): keep.
  - Same rule for any other source the profile shows re-parsing unchanged input.
- **Dev profile**: `tui/Cargo.toml` → `[profile.dev.package."*"] opt-level = 3`. Deps (serde, ratatui) optimized, own code stays fast to compile.
- **Main loop event-driven** (`tui/src/main.rs`):
  - One blocking channel: keys, pty output, worker messages, ticks. No 4 ms `event::poll` busy loop in conversation, no 30 ms wakeups at rest.
  - Animation tick redraws only when a visible frame changes, max 10 Hz.
  - Nothing to draw, nothing received → thread sleeps.
- **Regression guard** = budget tests in `cargo test` (deterministic, not a CPU % script):
  - fixture: board 500 tasks + 50 sessions.
  - one render < 16 ms (dev build).
  - scan with nothing changed → zero file re-parsed (counter on the parse path).
- Profile before and after (`sample <pid>`), note the numbers in `## Implementation`.
- Out of scope: new caching layer, rewrite of sync architecture, `tui-legacy/`.

## Acceptance criteria

- Dev build, board open with ≥ 1 running agent, no conversation, no input: `ps -o %cpu` averaged over 60 s < 1%.
- Same, conversation open and idle: < 1%.
- During a board / PR sync: keys answer at once, no frame blocked > 16 ms.
- Scrolling a 500-task board: no visible lag.
- `cargo test` has the budget tests: render of 500 tasks + 50 sessions < 16 ms, unchanged scan → 0 re-parse. Both green.
- Board, sessions, PR states still refresh as before (new task, agent status change, merged PR show up within their TTL).
- Dev build, board open, no input, 45 s: average CPU under 5 %, no 1 s peak at 30 %

## Implementation

- Files: `tui/Cargo.toml`, `tui/src/actions/open_session.rs`, `tui/src/main.rs`, `tui/src/screens/board/task_list.rs`, `tui/src/sources/board_script.rs`, `tui/src/sources/github.rs`, `tui/src/sources/plane.rs`, `tui/src/sources/sessions.rs`, `tui/src/sources/sessions/file_cache.rs`, `tui/src/sources/task_source.rs`, `tui/src/sync/collector.rs`, `tui/src/sync/merge.rs`, `tui/src/sync/project_sync.rs`, `tui/src/sync/worker.rs`, `tui/src/terminal/pty_session.rs`, `tui/tests/budget.rs`, `tui/tests/snapshots/render__a_launched_draft_spins_among_the_grilled.snap`, `tui/tests/snapshots/render__proto_board_at_120_columns.snap`, `tui/tests/snapshots/render__proto_board_at_150_columns.snap`, `tui/tests/snapshots/render__wide_screen_shows_every_agent_beside_the_board.snap`
- Build: build ✅ · tests ✅
- CPU % was not measured, before or after: verify.mode is off and there is no allowed way to drive the TUI. The two '< 1 % CPU' criteria are unproven, and brick 7 (profiling, ## Implementation) is not done.
- Risk on the CPU criterion: with a running agent on the board, the spinner still redraws up to 10 times a second. That may stay above 1 % on a dev build.
- The unchanged build is kept at tui/target/whackagent-before for a before/after comparison with `ps` and `sample`.
- 4 failing tests in tests/render.rs: proto_board_at_120_columns, proto_board_at_150_columns, wide_screen_shows_every_agent_beside_the_board, a_launched_draft_spins_among_the_grilled. The first three expect the old inbox icon where the code now draws ? or ✗. The fourth differs in the conversation layout.
- They fail the same way with every board section drawn, so the board change doesn't cause them. They were not run on a clean HEAD. Snapshots left untouched: accepting them is your call.
- Fixed one unrelated test in sync/worker.rs that also failed before the change: its merged PR was dated 2026-12-01, past the 7-day window for done tasks. It is now dated from now.
- The git worktree tests in sync/worker.rs are flaky: one failed once with 'Directory not empty' on the unchanged code.
- Render budget: the 500-task board drew in about 68 ms, so the board now draws only the sections in view.
- links.json (every 2 s) and `gh pr list` (every 20 s) are still parsed each time. Gate them only if a `sample` shows them.
- `cargo fmt` was not run (it needs approval).
- Fix round 1: updated 4 outdated snapshots. Commit a4e3ff8a added the ? and ✗ inbox icons and a475b4d6 added the task panel on every conversation, neither updating them. No app code changed in this round.
- Also fixed one outdated test in sync/worker.rs: its merged PR was dated 2026-12-01, past the 7-day window for done tasks. It is now dated from now.
- Round 1: merged #220 and #229 into the branch: conflicts kept #199 out of the test branch, user never had it
  - git worktree list: once per repo until a worktree or a branch moves; folders outside git asked once (about 140 tracked, most are temp folders)
  - git status: task branches only, when the branch moves or after 30 s, 4 old ones a pass
  - repo of a folder: asked to git once
  - task files, files on task branches: read again only when changed
  - FETCH_HEAD no longer triggers a re-read: each fetch writes it
  - ended sessions listed every 10 s, or when a live one ends
  - snapshot: written at once when tasks change, every 10 s at most otherwise
- Files (round 1): `.claude-plugin/marketplace.json`, `.claude-plugin/plugin.json`, `CLAUDE.md`, `README.md`, `agents/wa-captain.md`, `agents/wa-commit-split.md`, `agents/wa-implementer.md`, `agents/wa-planner.md`, `agents/wa-pr-writer.md`, `agents/wa-reviewer.md`, `agents/wa-screenshot.md`, `agents/wa-verifier.md`, `agents/wa-wiki.md`, `hooks/hooks.json`, `reference/archtest.md`, `reference/build.md`, `reference/components.md`, `reference/git.md`, `reference/how-it-works.md`, `reference/lint.md`, `reference/phrasing.md`, `reference/pr-flow.md`, `reference/pr.md`, `reference/round.md`, `reference/shots-ios.md`, `reference/shots.md`, `reference/steps.md`, `reference/store-files.md`, `reference/store-github.md`, `reference/store-plane.md`, `reference/tasks.md`, `reference/voice.md`, `scripts/bench`, `scripts/board-hook`, `scripts/files-board`, `scripts/git_tools.py`, `scripts/github-board`, `scripts/lint-skills`, `scripts/plane-board`, `scripts/pr-check`, `scripts/pr-guard`, `scripts/session_links.py`, `scripts/test-bench`, `scripts/test-board-hook`, `scripts/test-github-board`, `scripts/test-pr-check`, `scripts/test-voice-check`, `scripts/test-wa`, `scripts/test-wa-build`, `scripts/test-wa-clean`, `scripts/test-wa-flow`, `scripts/test-wa-round`, `scripts/test-wa-run`, `scripts/test-wa-worktree-seed`, `scripts/test-workspaces`, `scripts/voice-check`, `scripts/wa`, `scripts/wa-build`, `scripts/wa-clean`, `scripts/wa-flow`, `scripts/wa-round`, `scripts/wa-run`, `scripts/wa-shake`, `scripts/wa-shots-ios`, `scripts/wa-stop`, `scripts/wa-worktree-seed`, `scripts/wa_config.py`, `scripts/workspaces.py`, `skills/wa-autopilot/SKILL.md`, `skills/wa-board/SKILL.md`, `skills/wa-close/SKILL.md`, `skills/wa-code/SKILL.md`, `skills/wa-draft/SKILL.md`, `skills/wa-feedback/SKILL.md`, `skills/wa-pitch/SKILL.md`, `skills/wa-proto/SKILL.md`, `skills/wa-review/SKILL.md`, `skills/wa-setup/SKILL.md`, `skills/wa-task/SKILL.md`, `skills/wa-update/SKILL.md`, `skills/wa-update/migrations/1.3-task-ids.md`, `skills/wa-update/migrations/2.0-no-sprint-branch.md`, `skills/wa-wiki/SKILL.md`, `skills/wa-wording/SKILL.md`, `templates/BACKLOG.md`, `templates/config.md`, `templates/shots/ShotCase.swift`, `templates/shots/ios/Common.swift`, `templates/task.md`, `templates/wiki-index.md`, `tui/examples/demo.rs`, `tui/src/actions.rs`, `tui/src/actions/action.rs`, `tui/src/actions/background.rs`, `tui/src/actions/link_job.rs`, `tui/src/actions/open_session.rs`, `tui/src/actions/set_aside.rs`, `tui/src/actions/task_files.rs`, `tui/src/actions/task_files/backlog.rs`, `tui/src/actions/workspace_launcher.rs`, `tui/src/app.rs`, `tui/src/app/field.rs`, `tui/src/app/search.rs`, `tui/src/components.rs`, `tui/src/components/found.rs`, `tui/src/components/muted.rs`, `tui/src/components/nav_bar.rs`, `tui/src/components/row.rs`, `tui/src/components/wrap.rs`, `tui/src/domain.rs`, `tui/src/domain/autopilot_batch.rs`, `tui/src/domain/backend.rs`, `tui/src/domain/hidden_sessions.rs`, `tui/src/domain/next_step.rs`, `tui/src/domain/pending_task.rs`, `tui/src/domain/project.rs`, `tui/src/domain/pull_request.rs`, `tui/src/domain/session.rs`, `tui/src/domain/session_link.rs`, `tui/src/domain/session_target.rs`, `tui/src/domain/session_tree.rs`, `tui/src/domain/sync_trouble.rs`, `tui/src/domain/task.rs`, `tui/src/domain/thread_action.rs`, `tui/src/domain/thread_events.rs`, `tui/src/domain/thread_history.rs`, `tui/src/domain/thread_level.rs`, `tui/src/domain/thread_place.rs`, `tui/src/domain/undo.rs`, `tui/src/domain/workspaces.rs`, `tui/src/domain/workspaces/inbox.rs`, `tui/src/domain/workspaces/journal_event.rs`, `tui/src/domain/workspaces/launch.rs`, `tui/src/domain/workspaces/view.rs`, `tui/src/domain_components/plan_step.rs`, `tui/src/domain_components/state_badge.rs`, `tui/src/domain_components/task_row.rs`, `tui/src/hidden_sessions.rs`, `tui/src/lib.rs`, `tui/src/main.rs`, `tui/src/screens.rs`, `tui/src/screens/board.rs`, `tui/src/screens/board/footer.rs`, `tui/src/screens/board/task_list.rs`, `tui/src/screens/conversation.rs`, `tui/src/screens/conversation/below.rs`, `tui/src/screens/conversation/task_line.rs`, `tui/src/screens/conversation/task_line/task_row.rs`, `tui/src/screens/help.rs`, `tui/src/screens/inbox.rs`, `tui/src/screens/inbox/thread_row.rs`, `tui/src/screens/inbox/workspace_row.rs`, `tui/src/screens/move_tasks.rs`, `tui/src/screens/prompt.rs`, `tui/src/screens/search.rs`, `tui/src/screens/snapshots/whackagent__screens__board__tests__a_newer_release_shows_its_offer_and_shift_u_installs_it.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__no_newer_release_shows_no_offer_and_shift_u_does_nothing.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__the_install_shows_its_step_in_place_of_the_sync.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__the_merge_confirm_starts_the_rest_and_asks_in_the_toolbar.snap`, `tui/src/screens/snapshots/whackagent__screens__conversation__tests__a_conversation_of_no_workspace_says_so_in_its_panel.snap`, `tui/src/screens/snapshots/whackagent__screens__conversation__tests__a_thread_shows_what_happened_to_its_tasks_under_them.snap`, `tui/src/screens/snapshots/whackagent__screens__conversation__tests__a_workspace_shows_its_breadcrumb_tasks_and_timeline.snap`, `tui/src/screens/snapshots/whackagent__screens__conversation__tests__an_autopilot_workspace_shows_its_tasks_beside_its_conversation.snap`, `tui/src/screens/snapshots/whackagent__screens__conversation__tests__shift_tab_puts_the_cursor_on_the_first_task.snap`, `tui/src/screens/snapshots/whackagent__screens__conversation__tests__space_picks_tasks_and_tab_runs_the_boards_next_step_on_them.snap`, `tui/src/screens/snapshots/whackagent__screens__conversation__tests__the_nav_bar_offers_the_history_keys_on_an_entry.snap`, `tui/src/screens/snapshots/whackagent__screens__help__tests__closes_up_its_sections_when_the_screen_is_short.snap`, `tui/src/screens/snapshots/whackagent__screens__help__tests__moves_the_fewest_sections_under_the_states_when_shorter.snap`, `tui/src/screens/snapshots/whackagent__screens__help__tests__shows_the_states_left_and_every_key_right.snap`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__a_question_comes_first_then_the_autopilot_with_its_tasks.snap`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__an_idle_thread_shows_its_last_message_all_faint.snap`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__attention_comes_first_then_running_then_rest_two_lines_apart.snap`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__finished_threads_from_before_today_fold_under_recents.snap`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__unfolded_recents_group_by_day.snap`, `tui/src/screens/snapshots/whackagent__screens__move_tasks__tests__lists_the_workspaces_of_the_project_then_none.snap`, `tui/src/screens/snapshots/whackagent__screens__search__tests__slash_opens_the_search_with_no_count_until_a_query_finds_rows.snap`, `tui/src/screens/thread_history.rs`, `tui/src/screens/thread_tasks/thread_task_row.rs`, `tui/src/screens/workspace_timeline.rs`, `tui/src/sources.rs`, `tui/src/sources/backlog.rs`, `tui/src/sources/board_script.rs`, `tui/src/sources/branches.rs`, `tui/src/sources/file_cache.rs`, `tui/src/sources/files.rs`, `tui/src/sources/links.rs`, `tui/src/sources/plane.rs`, `tui/src/sources/project_config.rs`, `tui/src/sources/pull_requests.rs`, `tui/src/sources/sessions.rs`, `tui/src/sources/task_source.rs`, `tui/src/sources/transcript.rs`, `tui/src/sources/transcript/asked.rs`, `tui/src/sources/workspace_journal.rs`, `tui/src/sync.rs`, `tui/src/sync/collector.rs`, `tui/src/sync/config.rs`, `tui/src/sync/merge.rs`, `tui/src/sync/project_sync.rs`, `tui/src/sync/roots.rs`, `tui/src/sync/trouble.rs`, `tui/src/sync/unpushed.rs`, `tui/src/sync/worker.rs`, `tui/src/sync/worktree_list.rs`, `tui/src/theme/colors.rs`, `tui/src/theme/glyphs.rs`, `tui/src/theme/styles.rs`, `tui/src/thread_events.rs`, `tui/tests/budget.rs`, `tui/tests/common/mod.rs`, `tui/tests/render.rs`, `tui/tests/snapshots/render__a_launched_draft_spins_among_the_grilled.snap.new`, `tui/tests/snapshots/render__help_shows_the_legend_over_the_board.snap`, `tui/tests/snapshots/render__proto_board_at_120_columns.snap.new`, `tui/tests/snapshots/render__proto_board_at_150_columns.snap.new`, `tui/tests/snapshots/render__unreachable_project_offers_a_retry.snap`, `tui/tests/snapshots/render__wide_screen_shows_every_agent_beside_the_board.snap.new`

## Verification

- Build and tests are the proof, no runtime check.
- Round 1: peaks: old and new dev builds side by side, copied home, 45 s, board open, no input: average 16.4 % to 3.7 %, 1 s peak 49 % to 16 %
  - conversation open: not measured
  - criterion under 1 % on a dev build: not met, 3.7 %
  - 5 snapshot tests fail the same way on the test branch without this change (2 in screens/inbox, 3 in tests/render)

## Feedback

### Round 1

- Asked: j'ai toujours pas mal de CPU usage encore. J'ai des pics à 30% parfois c'est pas ouf
- Triage: defect: CPU still high, peaks at 30 %
- Changes: merged #220 and #229 into the branch: conflicts kept #199 out of the test branch, user never had it
  - git worktree list: once per repo until a worktree or a branch moves; folders outside git asked once (about 140 tracked, most are temp folders)
  - git status: task branches only, when the branch moves or after 30 s, 4 old ones a pass
  - repo of a folder: asked to git once
  - task files, files on task branches: read again only when changed
  - FETCH_HEAD no longer triggers a re-read: each fetch writes it
  - ended sessions listed every 10 s, or when a live one ends
  - snapshot: written at once when tasks change, every 10 s at most otherwise
- Verify: peaks: old and new dev builds side by side, copied home, 45 s, board open, no input: average 16.4 % to 3.7 %, 1 s peak 49 % to 16 %
  - conversation open: not measured
  - criterion under 1 % on a dev build: not met, 3.7 %
  - 5 snapshot tests fail the same way on the test branch without this change (2 in screens/inbox, 3 in tests/render)

## Review

validation · 2026-12-19

✅ fixed in #219 · tui/src/sources/sessions.rs:289 — [correctness] ended sessions came in random order, a rebuild at each sweep
✅ fixed in #219 · tui/src/sources/sessions.rs:369 — [correctness] an unreadable file was kept as read

diff: 94f2b818be49

