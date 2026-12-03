---
issue: 11
status: to-close
wiki: [[tui]]
note: Grilled 2026-12-02 with the TUI rewrite + conventions split.
created: 2026-12-02
---

## Context / Decisions

proto: [[protos/tui]] · https://claude.ai/artifact/7SyqsVVkDL2t5SmdREPb8G (validated v7)

- Port of the validated "crochet" design (artifact https://claude.ai/artifact/1jEFtZzztwzhprF2dZxriT, proposal F), refined by the new `/wa-proto`.
- Nav: logo line full width + progress. Project tabs: selected = project color background, dark bold text; others in their color. `[ ]` / `← →` switch, tab remembered.
- Board grouped by sprint with a bracket (`┌─ name` italic secondary, `│` rail, `└─`). Every row has its state icon; sorted by step; blank line between steps; unsprinted tasks last without header; last 3 done + `+ n fini`.
- Display states from #14: ⏸ interrupted, 🔒 held by someone else / orphan, ⚠ unpushed.
- ↵ opens the conversation (#14). PR number at right, blue underlined, cmd+click opens it (OSC 8). Task numbers not links.
- Project tab grey when the project has no live agent and no PR to merge; the selected tab keeps its project color.
- `{` / `}` move the open project one slot left / right; order saved in the cache, restored at launch.

## Acceptance criteria

- 1-cell margin around the screen.
- Done tasks in a "Terminés" section at the bottom, collapsed by default, ↵ toggles, grouped by sprint, icon not colored.
- A project with a task to test or to close, or a running agent, shows a colored tab.
- The progress indicator animates while a sync runs.
- Rows keep their order across refreshes.

- Rendering matches the proto at 150, 120 and 80 columns (`--render`).
- ↵ on any row never opens a URL.
- cmd+click on `PR #54` opens the PR in iTerm.
- Switching tab keeps the cursor per project.
- `}` then relaunch: the project stays in its new slot.

## Implementation

stacked on: wa/10-add-conversation-and-task-collection @ 849f422

- Board by sprint with bracket, rows sorted by step, blank line between steps, unsprinted last, done section (last 3 + `+ n finis`, display only).
- Tabs (`components/tab_bar.rs`): open tab in project color, others in theirs, grey when no busy session and no PR to merge. `[ ]` `← →` `h l` switch (wrap), `{ }` move (saved in `~/.cache/whackagent/tabs.json` with the open root, restored at launch).
- Cursor per project, kept across tab switches; scrolling keeps it in view. `↓↑ j k`.
- PR number at the right, OSC 8 link reprinted after each frame (`hyperlinks.rs`, links collected by the stateful widgets). ↵ → `Msg::Open` → no-op until #14, never a URL.
- Sessions left the board (proto): #12 shows them. `state_badge::of_session` removed.
- Cache and tab preferences share `sync/json_file.rs`.
- Not shown yet: held / unpushed glyphs (no claims or unpushed data in #10), interrupted (#14). Done section only in fixtures: #10 drops done tasks, no close date.
- Board 100 columns at 120 (proto 78: agents panel = #12). Tab bar cut at board width; open tab may be off screen at 80.
- Rebased on #10 round 2: conflict in `sync/cache.rs` resolved (JsonFile + merges).
- Proof: clippy clean, build ✅, 197 tests (render 150x40 / 120x30 / 80x24 from the proto's 7 projects, ↵ never a URL, OSC 8 escape and positions, cursor per project, `}` survives relaunch, grey tab).

- Round 2 (feedback): 1-cell screen margin (`spacing::SCREEN_MARGIN`); done tasks in one "Terminés" row at the bottom, folded by default, ↵ toggles (per project, not saved), unfolded grouped by sprint, newest first; tab colored when a session runs or a task is to-test / to-close; spinner on a 100 ms `Msg::Tick` only while syncing or a task codes; rows sorted by (step, key), sprints by name; done icon blank + dim. Cursor = `BoardRow { Task, DoneSection }`. 215 tests.
- Open: at 150 columns the margin pushes `? aide` off the toolbar.

## Review

### validation · 2026-12-03

Lenses: style ✓ · elegance ✓ · structure ✓ · correctness ✓.
12 findings, 3 major. Fixed at top of stack (#13 branch): tab save error is a notice, no longer quits (major); done tasks without a date newest number first; manual Rect page → `Viewport` component; dead state-badge arm; sections built once per frame; `TaskRow` + tones → `domain_components`; preferences out of `sync`. Already fixed later: tab bar scrolls with chevrons (major), `? aide` at 150 cols (major), stale tab roots dropped, list scroll keeps its place, deferred-work comment gone.

## Verification

manual validation — not run by agent (`verify.mode: off`). cmd+click on a PR in iTerm: yours.

## Feedback

- Round 2 · "padding de 1 … plus aéré" · "section collapsable \"Terminés\" … masqués par défaut" · "le projet \"whackagent\" est pas affiché en couleur" · "l'animation du progress indicator ne bouge pas" · "L'ordre des taches change" · "L'icone des mergées/done ne doit pas être colorée … garder le groupement dans le sprint" → adjustments 1, 2, 3, 6 (criteria updated), defects 4, 5. Implementer. Review deferred. Run: yours.

### sprint test · 2026-12-03

The sprint was tested on one branch (`sprint/tui-test`). Every feedback fix from that testing, and every review fix, sits at the top of the stack on `wa/13-add-multi-select-actions` (PR #26): they build on #13 code, so they couldn't go back to their own branch (user call).
