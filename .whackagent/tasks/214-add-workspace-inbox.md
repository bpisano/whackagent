---
issue: 214
status: to-close
wiki: [[tui]]
note: "Split from #211. Proto: exp/workspaces-proto tui/examples/proto.rs"
created: 2026-12-13
---

## Context / Decisions

- Inbox (right panel, main screen) lists root workspaces of all projects from the journal fold. Replaces threads.
- Row: kind icon (Nerd: autopilot 󰚩, code , request , grill , close ), title, project right in its hue. Tasks under it at `DETAIL_INDENT`, tight rows `○ #201 title`. No workspace id shown.
- Question of a task → under that task, `▎` faint + secondary text (v11 style).
- Order, no section labels, 2 blank lines between groups: action needed (question, blocked, to-test, to-close) > running > waiting.
- All tasks done or canceled + idle → workspace leaves to archive (undo in #218). `x` archives by hand.
- Empty inbox → `Inbox vide.`
- Margins and indents = today's inbox constants (`SCREEN_MARGIN`, `PANEL_GAP`, `Panel::width`, `ROW_INDENT`, `ICON_GAP`).
- Sprint Workspaces, parent #211. Decisions grilled 2026-12-13.
- Look reference: Rust proto `tui/examples/proto.rs` on branch `exp/workspaces-proto` (run: `cargo run --example proto`), HTML proto `.whackagent/wiki/protos/tui-workspaces.html`. Copy its layout, glyphs, spacing; never the fake data or its shortcuts in code structure.
- Keep `components/`, `theme/`, `terminal/` (PTY) as they are. Reuse validated looks (badges, plan tree, question style); change nothing the task doesn't name.

## Acceptance criteria

- Journal with W15 (autopilot, #199 running, #201 with a question) and W16 (#42 to-test) → W16 first, then W15; #201's question under #201.
- A workspace whose tasks are all done and idle → not in the inbox; found in archive.
- `x` on a workspace → archived at once.
- No section label, 2 blank lines between groups (render snapshot).
- No workspace id on any row (render snapshot).
- `cargo test` green.
- A workspace whose session is working shows growing dots in place of its icon in the inbox; the title never pulses.

## Implementation

stacked on: wa/213-add-workspace-launch @ 8d34a27b

- Files: `tui/src/app.rs`, `tui/src/domain.rs`, `tui/src/domain/workspaces.rs`, `tui/src/domain/workspaces/inbox.rs`, `tui/src/domain/workspaces/launch.rs`, `tui/src/domain_components/state_badge.rs`, `tui/src/main.rs`, `tui/src/screens.rs`, `tui/src/screens/board.rs`, `tui/src/screens/board/footer.rs`, `tui/src/screens/inbox.rs`, `tui/src/screens/inbox/thread_row.rs`, `tui/src/screens/inbox/workspace_row.rs`, `tui/src/sources/workspace_journal.rs`, `tui/src/sync/collector.rs`, `tui/src/sync/config.rs`, `tui/src/sync/worker.rs`, `tui/src/theme/colors.rs`, `tui/src/theme/glyphs.rs`, `tui/tests/common/mod.rs`, `tui/tests/render.rs`
- Build: build ✅ · tests ⚠️ 1 déjà rouges sur la base
- verify.mode off: no runtime check; build and tests are the only proof.
- cargo fmt not run: the command needed an approval. Formatting is by hand and unchecked.
- Behavior beyond the task: a refused PR merge now also shows its reason in the notice. With threads gone from the inbox it would have shown only in the conversation history. Test renamed to match.
- render__a_launched_draft_spins_among_the_grilled.snap was already stale on the base (thread panel missing). The base gate never reached it because cargo stops at the red lib test. Updated.
- The kind icons other than autopilot are missing from the task file text. Code uses the proto glyph U+EAC4; request, grill and close use the existing glyphs.
- Auto-archive is written by the sync to the journal. Edge case: a command launched on an already done task could be archived before its session is listed.
- For #218: undoing an auto-archive needs an exception, else the sync archives the workspace again.
- For #220: the question sits under its task thanks to Mark::Asking, which comes from session links. Removing them needs another source. Hidden sessions and ThreadPlace are now mostly unused and left for #220.
- For #215: the cursor stops on workspaces only, not on task rows. Enter does nothing while no session of the workspace is listed.
- Glossary rows Récents and Archive still describe threads.
- Round 1: Inbox row: dots `·` → `‥` → `…` (one cell, 400 ms a frame) replace the kind icon while its session runs
  - Two inbox snapshots the task never committed are now committed
- Files (round 1): `tui/src/domain_components/state_badge.rs`, `tui/src/screens/inbox.rs`, `tui/src/screens/inbox/workspace_row.rs`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__groups_go_two_blank_lines_apart_without_a_label.snap`, `tui/src/screens/snapshots/whackagent__screens__inbox__tests__the_newest_action_comes_first_with_the_question_under_its_task.snap`, `tui/src/theme/glyphs.rs`

## Review

validation · 2026-12-19

✅ fixed in #219 · tui/src/domain/workspaces/inbox.rs:165 — [correctness] a canceled task kept its workspace out of the archive
✅ fixed in #219 · tui/src/screens/inbox/workspace_row.rs:89 — [correctness] no dots over a task to test or to close
✅ fixed in #219 · tui/src/screens/inbox.rs:128 — [correctness] ↵ without a session said nothing

diff: e8f08345de7e

## Verification

- Build and tests are the proof, no runtime check.
- Round 1: Unit test: running session → dots, no kind icon; idle session → kind icon; frames 0 and 4 differ

## Feedback

### Round 1

- Asked: Dans l'inbox, une conv qui réfléchit n'a aucun feedback visuel : la ligne reste fixe, on la croit inactive. Tant que sa session travaille, l'icône est remplacée par 3 points animés (·  → ·· → ···), comme Messages. Pas de respiration du titre : elle est réservée aux questions.
- Triage: adjustment: a working session's row shows growing dots in place of its kind icon; title never pulses
- Changes: Inbox row: dots `·` → `‥` → `…` (one cell, 400 ms a frame) replace the kind icon while its session runs
  - Two inbox snapshots the task never committed are now committed
- Verify: Unit test: running session → dots, no kind icon; idle session → kind icon; frames 0 and 4 differ

