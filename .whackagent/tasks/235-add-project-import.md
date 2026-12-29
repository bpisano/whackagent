---
issue: 235
status: to-close
wiki: "[[tui]]"
note:
created: 2026-12-29
---

## Context / Decisions

> La barre des projets devient vite désorganisée lorsque j'ai plein de projets et prototypes. Je veux :
> - appuyer sur + pour ajouter un nouveau projet : une nouvelle vue d'import, où je navigue dans mon arborescence, recherche rapidement des dossiers, avec les projets qui contiennent un .whackagent en suggestion
> - si le projet ajouté n'a pas de .whackagent, me proposer de le setup, à la même manière que l'update

Validated proto: `.whackagent/wiki/protos/235-add-project-import.html` (untracked, in the main checkout). Its layout, keys and copy are the reference.

**Project list**
- The tab bar shows only the projects the user added. Sessions and transcripts never add a tab anymore.
- The list is `tabs.json` (`Tabs`), saved through `Flow::SaveTabs`. `Collector::discover`, `look_again` and `track_new` track the added projects only.
- First launch after the change: saved tabs with a `.whackagent/config.md` stay, the others leave. Done once: a project added later without a config stays.
- `x` on the focused tab removes the project. Its files and sessions are untouched, its workspaces leave the inbox and come back when it is added again.
- `u` / `r` undo and redo the removal: new `Reversible` case, the tab goes back to its place.
- A dim `+` ends the tab bar. No project → empty state offering `+`.

**Import view**
- `+` on the board or the tabs opens it full screen, new `Mode`, nav bar subtitle `Ajouter un projet`.
- One column, `BOARD_MAX_WIDTH` at most, the whole page scrolls: `Suggestions`, then `Dossiers`. The title of the section holding the cursor is strong, the other dim. No suggestion → no section.
- `Suggestions`: main checkouts with a `.whackagent/config.md`, not added yet. Name, then parent path aligned in a column. Linked worktrees left out.
- `Dossiers`: tree from the home folder, all folded at first. `▸` `▾` before a folder with subfolders, faint wires `├─ └─ │`. Right side, dim: `ajouté` or `.whackagent`. Added folders are dim.
- Keys: `↑↓` rows, `{ }` sections, `↵` folds or unfolds, `→` unfolds, `←` folds or goes to the parent, `+` adds the row, `/` search, `esc` closes. `↵` on a suggestion adds it.
- `+` on an added folder opens its tab. Adding opens the new tab on its board.
- Hidden folders are not listed.

**Search**
- Same bar, keys and highlight as the main screen (`Search`, `Found`): `/`, `↵` to walk, `n` / `b`, `esc`, result count. Case-insensitive substring on the folder name.
- Suggestions never move or hide: found names are only highlighted. `n` / `b` walk them first, then the tree.
- The tree keeps only found folders and the dim folders leading to them, unfolded, even when never opened. Leaving the search keeps the cursor's folder in view.
- `↵` on a found folder while walking leaves the search and unfolds it.

**Folder scan**
- One background scan of the home folder feeds the search and the suggestions. It never blocks the UI: results show as they come.
- Skipped: hidden folders, `~/Library`, `node_modules`, build outputs, symlinks. Unreadable folder → skipped silently.

**Setup**
- Added project with no `.whackagent/config.md` → row `Configurer whackagent` on top of its board, where the update offer goes. Icon: a gear, new glyph in `theme/glyphs.rs`. The update keeps `↻`.
- `↵` starts `/wa-setup` in the project and opens its conversation at once: setup asks from the start.
- Left before the end → the row spins, or shows `?` while a question waits. `↵` reopens the conversation.
- Config written → the row goes away, the board loads. Setup and update are never offered together.

**Out of scope**: folders outside home, adding several projects at once, creating a folder, mouse.

## Acceptance criteria

- [ ] A Claude session in a project not added → no new tab, nothing in the inbox
- [ ] First launch with old tabs → only those with a `.whackagent/config.md` remain
- [ ] `+` on the board → import view, cursor on the first suggestion
- [ ] Suggestions list a configured project unused for weeks, never one already added nor a linked worktree
- [ ] Suggestion paths start on the same column
- [ ] `↵` on a folder → its subfolders show under it with wires, `↵` again folds it
- [ ] `/` then a name deep in a folder never opened → it shows highlighted under its parents
- [ ] Typing a search → suggestions stay in place, found ones highlighted, `n` / `b` go through suggestions then folders
- [ ] The view opens and takes keys while the scan still runs
- [ ] `+` on a folder → view closes, new tab open, still there after a restart
- [ ] `+` on a folder marked `ajouté` → its tab opens, no duplicate
- [ ] Project without config → gear row `Configurer whackagent`, never the `↻` of the update
- [ ] `↵` on that row → `/wa-setup` conversation opens. Setup finished → row gone
- [ ] `x` on a tab → tab and its workspaces leave, `u` brings them back at the same place
- [ ] Last project removed → empty state offers `+`

## Implementation

- Files: `README.md`, `tui/examples/demo.rs`, `tui/src/actions.rs`, `tui/src/app.rs`, `tui/src/app/import.rs`, `tui/src/app/search.rs`, `tui/src/components/found.rs`, `tui/src/components/tab_bar.rs`, `tui/src/domain.rs`, `tui/src/domain/folders.rs`, `tui/src/domain/project.rs`, `tui/src/domain/tabs.rs`, `tui/src/domain/undo.rs`, `tui/src/main.rs`, `tui/src/preferences.rs`, `tui/src/screens.rs`, `tui/src/screens/board.rs`, `tui/src/screens/board/footer.rs`, `tui/src/screens/board/sections.rs`, `tui/src/screens/board/task_list.rs`, `tui/src/screens/conversation.rs`, `tui/src/screens/help.rs`, `tui/src/screens/import_project.rs`, `tui/src/screens/search.rs`, `tui/src/screens/snapshots/whackagent__screens__board__tests__a_mixed_selection_offers_its_next_step_with_a_count.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__a_newer_release_shows_its_offer_and_shift_u_installs_it.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__a_pending_update_spins_and_takes_no_enter.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__a_project_without_config_offers_its_setup_until_it_asks.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__an_update_session_asking_shows_a_question_and_enter_opens_it.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__no_newer_release_shows_no_offer_and_shift_u_does_nothing.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__r_asks_to_release_an_orphan_lock-2.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__r_asks_to_release_an_orphan_lock.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__task_files_offer_sprint_and_cancel-2.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__task_files_offer_sprint_and_cancel.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__the_install_shows_its_step_in_place_of_the_sync.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__the_merge_confirm_starts_the_rest_and_asks_in_the_toolbar.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__the_sprint_field_sits_above_its_keys.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__the_toolbar_counts_the_picked_tasks.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__the_update_row_tops_the_board_and_enter_runs_it.snap`, `tui/src/screens/snapshots/whackagent__screens__board__tests__without_a_project_the_board_offers_to_add_one.snap`, `tui/src/screens/snapshots/whackagent__screens__help__tests__closes_up_its_sections_when_the_screen_is_short.snap`, `tui/src/screens/snapshots/whackagent__screens__help__tests__marks_the_cut_and_keeps_the_close_key_when_nothing_fits.snap`, `tui/src/screens/snapshots/whackagent__screens__help__tests__moves_the_fewest_sections_under_the_states_when_shorter.snap`, `tui/src/screens/snapshots/whackagent__screens__help__tests__shows_the_states_left_and_every_key_right.snap`, `tui/src/screens/snapshots/whackagent__screens__import_project__tests__a_search_keeps_the_suggestions_and_shows_a_deep_folder_under_its_parents.snap`, `tui/src/screens/snapshots/whackagent__screens__import_project__tests__enter_unfolds_a_folder_under_wires_then_folds_it.snap`, `tui/src/screens/snapshots/whackagent__screens__import_project__tests__plus_opens_the_view_on_the_first_suggestion.snap`, `tui/src/screens/snapshots/whackagent__screens__search__tests__slash_opens_the_search_with_no_count_until_a_query_finds_rows.snap`, `tui/src/sources.rs`, `tui/src/sources/folder_scan.rs`, `tui/src/sources/project_config.rs`, `tui/src/sources/projects.rs`, `tui/src/sync/collector.rs`, `tui/src/sync/config.rs`, `tui/src/sync/project_sync.rs`, `tui/src/sync/worker.rs`, `tui/src/theme/glyphs.rs`, `tui/src/theme/spacing.rs`, `tui/tests/common/mod.rs`, `tui/tests/snapshots/render__a_launched_task_to_do_spins_among_the_coded.snap`, `tui/tests/snapshots/render__a_project_without_plugin_says_to_reinstall.snap`, `tui/tests/snapshots/render__empty_board_shows_the_nav_bar_and_toolbar.snap`, `tui/tests/snapshots/render__empty_project_opens_its_tab.snap`, `tui/tests/snapshots/render__help_shows_the_legend_over_the_board.snap`, `tui/tests/snapshots/render__launched_tasks_to_test_spin_in_place.snap`, `tui/tests/snapshots/render__loading_board_waits_for_the_first_projects.snap`, `tui/tests/snapshots/render__narrow_screen_hides_the_agents.snap`, `tui/tests/snapshots/render__proto_board_at_120_columns.snap`, `tui/tests/snapshots/render__proto_board_at_150_columns.snap`, `tui/tests/snapshots/render__proto_board_at_80_columns.snap`, `tui/tests/snapshots/render__stale_project_keeps_its_tasks_with_a_notice.snap`, `tui/tests/snapshots/render__unfolded_done_tasks_go_by_sprint.snap`, `tui/tests/snapshots/render__unreachable_project_offers_a_retry.snap`, `tui/tests/snapshots/render__wide_screen_shows_every_agent_beside_the_board.snap`
- Build: ✅ wa check green
- App not run (verify off): build, tests and screen snapshots are the proof
- A setup whose turn ended without a config shows `?`: it waits on the user
- Only a removal is undone by `u`, not an addition: `x` does it
- Folder names skipped: node_modules, target, build, dist, DerivedData, Pods, venv, __pycache__
- `sprint/workspaces` merged in after #238 landed, conflicts in `README.md` and `tui/src/app.rs` imports
- Two sync worker tests on pushed deliveries timed out in two early runs, cause not found, then green in every run since

## Review

validation · 2026-12-29

✅ fixed · tui/src/main.rs:133 — [correctness] `--render --live <project>` rewrote the shared snapshot without the other projects
✅ fixed · tui/src/app.rs:1303 — [correctness] `x` then `u` forgot a running setup or update, a second one could start
✅ fixed · tui/src/sync/collector.rs:470 — [correctness] an added linked worktree never got its sessions
🟡 tui/src/app.rs:2313 — [correctness] `r` in a conversation can remove the project on screen → leave the conversation first
🟡 tui/src/screens/board/footer.rs:71 — [correctness] tabs hint shows `u annuler` with nothing to undo → show it only with an action to undo
🟡 tui/src/app.rs:1270 — [style] doc comments past the wrap width, also domain/tabs.rs:8, board/sections.rs:98 → rewrap

diff: 197faac007c5

## Verification

- Session in a project not added: the sync tracks the `tabs.json` roots only, transcript discovery deleted
- First launch with old tabs: `Tabs::into_chosen` keeps the roots with a `.whackagent/config.md`, saved at once with a `chosen` marker, runs once
- `+` on the board: `Mode::Import`, cursor on the first suggestion
- Suggestions come from the folder scan, not from activity; added projects and linked worktrees (`.git` is a file) left out
- Suggestion paths start after the widest suggested name
- `↵` toggles a folder, its subfolders drawn under wires
- `/` searches every folder scanned, shows what it finds under its parents, unfolded and highlighted
- Suggestions stay in place while a search is typed, `n`/`b` walk them, then the tree
- The scan runs on its own thread, answers in batches: the view takes keys with nothing listed yet
- `+` on a folder closes the view, opens the new tab, saves `tabs.json`
- `+` on a folder marked `ajouté` opens its tab, no duplicate
- No config: gear row `Configurer whackagent`; one offer at most, setup or update
- `↵` on it opens the `/wa-setup` conversation; row gone once the config is written
- `x` on a tab takes it and its workspaces out, `u` puts them back at the same place
- No project left: the empty state offers `+`

## Feedback
